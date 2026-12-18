//! Every route for every actor (SEC-MATRIX, SEC-01, SEC-02, SEC-03, SEC-06, ADR-0004, ADR-0025).
//!
//! The test reads the API description, takes the route and the permission it declares from it, and
//! runs the example request of the route (`examples.rs`) as every actor of the fixed list
//! (`actors.rs`) against the real server (the router, the use cases, the store; SQLite and
//! PostgreSQL). What each actor may do is written down in `actors.rs` by hand from the tables of
//! the documents; the answer of the server is compared with it:
//!
//! - *allowed*: the request is let in (what comes then is the business of the route);
//! - *refused*: nobody signed in is `auth.not-signed-in`; a person who lacks the permission is
//!   `access.forbidden`, but where they cannot know the project exists, `resource.not-found`, the
//!   very answer of a project that does not exist.
//!
//! The record of what ran (`tools/checks/sec-matrix-record.txt`) is compared with the file in the
//! repository, which SEC-MATRIX (xtask) holds against the API description: a route that is missing
//! from it fails the check.

use std::cell::Cell;
use std::collections::BTreeMap;

use axum::Router;
use axum::http::StatusCode;
use bb_api::LimitsConfig;
use bb_api::openapi::{Operation, operations};
use bb_api::permissions::Declared;
use bb_app::access::{Permission, StartingRole};
use bb_app::roles::SetFieldLevel;
use bb_core::access::{FieldLevel, PeopleLevel};
use bb_core::fields::Field;
use bb_core::id::{ProjectId, RoleId};
use bb_core::settings::{AGENTS_ENABLED, AI_APPS_ENABLED};
use bb_testing::{Failure, TestResult, each_database};

use super::actors::{
    Actor, Project, SETS_ISSUE_FIELDS, Where, actors, everything_seen, held_exactly,
    held_exactly_all, holds_in_some_project, initials, short_name, standing, top_of_the_tree,
    work_times_level,
};
use super::examples::{EXAMPLES, Example, INVALID_REQUEST, Quirk, request};
use super::record::Record;
use crate::sign_in_tests::http::{Browser, Reply, called};
use crate::sign_in_tests::policy_rig::{Member, Org};
use crate::sign_in_tests::rig::{PASSWORD, Rig, Tries};
use crate::sign_in_tests::status::app_with_probe_and_limits;

/// What the server must answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Expect {
    /// The request is let in.
    Allowed,
    /// Nobody is signed in: `auth.not-signed-in`.
    NotSignedIn,
    /// The actor knows the place and lacks the permission: `access.forbidden`.
    Forbidden,
    /// The actor may not know about the project: `resource.not-found`.
    NotFound,
    /// An access key at a route of the owner's own sign-in data: `auth.access-key-not-allowed`.
    NotForKeys,
    /// The request was answered `request.invalid`: the matrix built it wrong, or the route needs a
    /// decision for this actor. Never what the matrix expects, and never counted as let in
    /// (M10-F206), unless the row of the route names that answer.
    Invalid,
}

/// A route that lets in whoever holds the permission in at least one project, wherever it is.
fn expectation_when_held_in_some_project(actor: Actor, permission: Permission) -> Expect {
    if holds_in_some_project(actor, permission) {
        Expect::Allowed
    } else {
        Expect::Forbidden
    }
}

/// What a key is answered on a route of the person's own data: nothing, except the choices of the
/// person (*My settings*), which a key reads and, if it may change, changes.
fn keys_and_the_persons_own_data(actor: Actor, route: &Operation, example: &Example) -> Expect {
    if example.has(Quirk::KeysActAsThePerson) {
        return if route.reads() || actor.key_may_change() {
            Expect::Allowed
        } else {
            Expect::Forbidden
        };
    }
    Expect::NotForKeys
}

/// An agent never reaches what is its person's own (`/me/`): their settings, their timer, their
/// time (the routes of its sign-in data stay session only, like for every key). The routes that
/// read what is the same for everybody it reads like a key.
fn is_refused_as_the_persons_own(actor: Actor, route: &Operation, example: &Example) -> bool {
    actor.is_an_agent()
        && route.path.starts_with("/api/v1/me/")
        && (example.has(Quirk::KeysActAsThePerson)
            || matches!(route.needs, Declared::Permission(_)))
}

/// An agent reads its own record, and the example names an agent that is nobody's.
fn reads_its_own_record(actor: Actor, route: &Operation) -> bool {
    actor.is_an_agent() && route.id == "getAgent"
}

/// *Undo the run* is the person's own act: a key that may only look and an agent (which is not the
/// person) are refused before the run is looked up (`may_change_own`).
fn is_refused_as_the_persons_undo(actor: Actor, route: &Operation) -> bool {
    route.id == "undoRun" && (actor == Actor::KeySeeOnly || actor.is_an_agent())
}

/// What no agent does on the API whatever its role allows: the length of a bar and an accepted
/// warning are a person's judgement of people's time. And an agent of the organization sees no
/// project to move to but its own.
fn never_for_an_agent(actor: Actor, route: &Operation) -> Option<Expect> {
    if actor != Actor::AgentOfTheOrganization {
        return None;
    }
    match route.id.as_str() {
        "setTimeFactor" | "acceptWarning" => Some(Expect::Forbidden),
        "previewProjectMove" | "moveProject" => Some(Expect::NotFound),
        _ => None,
    }
}

/// What is answered before the permission of the route is looked at: a subject of a project the
/// person may not know, what a key or an agent may not reach, a person who is not signed in.
fn answered_before_the_permission(
    actor: Actor,
    route: &Operation,
    example: &Example,
) -> Option<Expect> {
    // A subject created in the target project is not there for a person who may not know it.
    if example.has(Quirk::NamesASubjectOfTheTarget)
        && actor.signed_in()
        && !standing(actor, Where::Target).knows
    {
        return Some(Expect::NotFound);
    }
    // A key never reaches its owner's own sign-in data (ADR-0025, decision 8); `signed-in` is about
    // the session of a browser: who is signed in, signing out.
    if reads_its_own_record(actor, route) {
        return Some(Expect::NotFound);
    }
    if is_refused_as_the_persons_own(actor, route, example)
        || is_refused_as_the_persons_undo(actor, route)
    {
        return Some(Expect::Forbidden);
    }
    if let Some(refused) = never_for_an_agent(actor, route) {
        return Some(refused);
    }
    if actor.has_a_key() && matches!(route.needs, Declared::SignedIn | Declared::OwnAccount) {
        return Some(keys_and_the_persons_own_data(actor, route, example));
    }
    if !actor.signed_in() || example.has(Quirk::FinishesAHalfDoneSignIn) {
        return Some(Expect::NotSignedIn);
    }
    // A lock or a draft belongs to an open editor of a signed-in person, never to a key.
    if actor.has_a_key() && example.has(Quirk::SessionOnly) {
        return Some(Expect::NotForKeys);
    }
    None
}

/// What the server must answer `actor` for `route`, from the table of `actors.rs`.
pub(super) fn expectation(actor: Actor, route: &Operation, example: &Example) -> Expect {
    if route.needs == Declared::Public {
        return Expect::Allowed;
    }
    if let Some(answered) = answered_before_the_permission(actor, route, example) {
        return answered;
    }
    if let Some(permission) = example.held_in_some_project() {
        return expectation_when_held_in_some_project(actor, permission);
    }
    if example.has(Quirk::ShownByWorkTimes)
        && matches!(route.needs, Declared::SignedIn)
        && work_times_level(actor) == PeopleLevel::Hidden
    {
        // Another person's work times, read by somebody who is shown no such person.
        return Expect::NotFound;
    }
    let permission = match route.needs {
        Declared::Public | Declared::SignedIn | Declared::OwnAccount => return Expect::Allowed,
        Declared::Permission(permission) => Some(permission),
        // The use case judges the record the request names; the example names the target project.
        Declared::ByRecord => example.permission_on_the_record(),
    };
    match permission {
        None => Expect::Allowed,
        Some(permission) => {
            if example.has(Quirk::FiltersWhatIsSeen) {
                return Expect::Allowed;
            }
            let on_the_target = example.record_permission().is_some();
            let in_the_target = route.path.contains("{project}")
                || example.has(Quirk::AtTheTargetProject)
                || example.has(Quirk::AnIssueOfTheTarget)
                || on_the_target;
            let at = if in_the_target {
                Where::Target
            } else {
                Where::Organization
            };
            let held = standing(actor, at);
            if example.has(Quirk::ListsTheIssuesSeen) {
                return if held.sees() {
                    Expect::Allowed
                } else {
                    Expect::NotFound
                };
            }
            if example.has(Quirk::AnIssueOfTheTarget)
                && !(held.sees() && held.permissions.contains(&Permission::SeeIssues))
            {
                // An issue that somebody else reported and that the person may not see is not there
                // for them.
                return Expect::NotFound;
            }
            // A record that is not seen is not found, before its permission is looked at.
            if at == Where::Target
                && (example.has(Quirk::HidesUnseen) || on_the_target)
                && !held.sees()
            {
                // What is inside a project is not told to a person who does not see it.
                Expect::NotFound
            } else if [Some(permission), example.also_needs()]
                .into_iter()
                .flatten()
                .all(|needed| held.permissions.contains(&needed))
            {
                let unknown_tag =
                    example.has(Quirk::NamesATagOfTheTarget) && !reads_issues_of_the_target(actor);
                if (at == Where::Target && example.has(Quirk::NeedsToSeeTheProject) && !held.sees())
                    || unknown_tag
                {
                    // A tag that exists only on an issue of the target project is not known to
                    // whoever does not read the issues there (SEC-06, WP-12).
                    Expect::NotFound
                } else {
                    Expect::Allowed
                }
            } else if at == Where::Target
                && (!held.knows
                    || ((example.has(Quirk::HidesUnseen) || on_the_target) && !held.sees()))
            {
                Expect::NotFound
            } else if example.has(Quirk::HidesThePerson)
                && !held
                    .permissions
                    .contains(&Permission::SeeWorkingHoursOfOthers)
            {
                // Another person's working hours: nobody learns whose days exist (ADR-0035).
                Expect::NotFound
            } else if example.has(Quirk::ShownByWorkTimes)
                && work_times_level(actor) == PeopleLevel::Hidden
            {
                // Another person's work times: nobody learns whose exist (ADR-0030, amendment M8).
                Expect::NotFound
            } else if example.has(Quirk::InTheTrash) || example.has(Quirk::TheirOwn) {
                // Whoever may not take it out is not told that it is in the trash, and a record
                // that is not the actor's own is not there for them.
                Expect::NotFound
            } else {
                Expect::Forbidden
            }
        }
    }
}

/// Whether the actor reads the issues of the target project: they see it and hold *See issues*.
fn reads_issues_of_the_target(actor: Actor) -> bool {
    let held = standing(actor, Where::Target);
    held.sees() && held.permissions.contains(&Permission::SeeIssues)
}

/// The refusals the matrix knows how to expect.
const KNOWN_REFUSALS: [&str; 3] = [
    "auth.not-signed-in",
    "access.forbidden",
    "auth.access-key-not-allowed",
];

/// What a reply is, for the comparison.
pub(super) fn seen(reply: &Reply) -> Expect {
    match reply.code() {
        "auth.not-signed-in" => Expect::NotSignedIn,
        "access.forbidden" => Expect::Forbidden,
        "resource.not-found" => Expect::NotFound,
        "auth.access-key-not-allowed" => Expect::NotForKeys,
        INVALID_REQUEST => Expect::Invalid,
        _ => Expect::Allowed,
    }
}

/// What a reply to `actor` is for the route of `example`: `request.invalid` is let in only where the
/// row of the route names it as an answer of its own, for every actor or for this one.
pub(super) fn seen_for(reply: &Reply, example: &Example, actor: Actor) -> Expect {
    match seen(reply) {
        Expect::Invalid
            if example.answers(INVALID_REQUEST) || example.answers_for(INVALID_REQUEST, actor) =>
        {
            Expect::Allowed
        }
        other => other,
    }
}

/// The server of the matrix: an organization with three projects and one person for each actor.
pub(super) struct Fixture<'a> {
    org: Org<'a>,
    app: Router,
    projects: BTreeMap<&'static str, ProjectId>,
    people: Vec<(Actor, String)>,
    /// The secrets of the access keys of the actors that come with one.
    keys: Vec<(Actor, String)>,
    /// The roles by their starting key, for the routes that name a role.
    roles: BTreeMap<String, RoleId>,
    numbers: Cell<u32>,
    /// Whether an agent of the organization is asked in this run: it reads documents as AI, so
    /// the example of *Never sent to AI* does not mark the project it works in then.
    agent_reads: bool,
}

impl<'a> Fixture<'a> {
    /// Whether an agent of the organization is asked in this run.
    pub(super) fn agent_reads(&self) -> bool {
        self.agent_reads
    }

    /// The rig behind the fixture.
    pub(super) fn rig(&self) -> &Rig {
        self.org.rig
    }

    /// The session of the administrator who set the organization up, for what the matrix has to
    /// make before a call (an invitation to take back).
    pub(super) fn admin_session(&self) -> &str {
        &self.org.admin.session
    }

    /// The project of the matrix.
    pub(super) fn project(&self, project: Project) -> ProjectId {
        self.projects[short_name(project)]
    }

    /// A person of the organization, for the routes that name one: the administrator.
    pub(super) fn a_person(&self) -> bb_core::id::UserId {
        self.org.admin.id
    }

    /// A role of the organization, for the routes that name one.
    pub(super) fn a_role(&self) -> Result<RoleId, Failure> {
        self.roles
            .get(StartingRole::Viewer.code())
            .copied()
            .ok_or_else(|| "the organization has no viewer role".into())
    }

    /// The person who set the organization up.
    pub(super) fn admin_id(&self) -> bb_core::id::UserId {
        self.org.admin.id
    }

    /// A number that no other call of the matrix had.
    pub(super) fn next_number(&self) -> u32 {
        let number = self.numbers.get() + 1;
        self.numbers.set(number);
        number
    }

    /// The projects of the matrix, the person of every actor, and what they hold.
    pub(super) async fn start(rig: &'a Rig) -> Result<Self, Failure> {
        let org = Org::start(rig).await?;
        let new_project = async |parent: Option<ProjectId>, project: Project| {
            org.project(parent, short_name(project))
                .await
                .map(|view| view.id)
        };
        let parent = new_project(None, Project::Parent).await?;
        let target = new_project(Some(parent), Project::Target).await?;
        let sibling = new_project(Some(parent), Project::Sibling).await?;
        let projects = BTreeMap::from([
            (short_name(Project::Parent), parent),
            (short_name(Project::Target), target),
            (short_name(Project::Sibling), sibling),
        ]);
        let roles = org.starting_roles().await?;
        // Only who holds the permissions of working hours adds them to a role (ADR-0025, amendment
        // M6): the administrator who makes the roles of the actors gives *HR* to themselves first.
        let hr = roles
            .get(StartingRole::Hr.code())
            .copied()
            .ok_or("no starting role HR")?;
        org.give_everywhere(&org.admin, hr).await?;
        let places = [parent, target, sibling];
        let mut people = Vec::new();
        let mut keys = Vec::new();
        let mut everyone = actors();
        everyone.extend(
            Permission::ALL
                .iter()
                .map(|permission| Actor::Exactly(Some(*permission))),
        );
        everyone.push(Actor::Exactly(None));
        everyone.extend([Actor::AgentWithoutWork, Actor::AgentOfTheOrganization]);
        everyone.extend(both_actors());
        for actor in everyone {
            if !actor.signed_in() {
                continue;
            }
            let email = format!("{}@example.test", actor.key());
            let started = rig.person(&org.admin.session, &email).await?;
            let member = Member {
                id: started.person.id,
                session: started.session_token,
            };
            if let Some(secret) = hold(&org, rig, actor, &member, &places, &roles).await? {
                keys.push((actor, secret));
            }
            people.push((actor, email));
        }
        // With a probe, so the status page of the administrators answers. The matrix asks about
        // permissions, not about limits: one key runs every route of the description, and there
        // are more of them than a key may ask for in a minute.
        let limits = LimitsConfig {
            access_key_requests_per_minute: u32::MAX,
            ..LimitsConfig::default()
        };
        let app = app_with_probe_and_limits(rig, None, limits);
        Ok(Self {
            org,
            app,
            projects,
            people,
            keys,
            roles,
            numbers: Cell::new(0),
            agent_reads: false,
        })
    }

    /// A browser of the actor, signed in (nobody's is not).
    pub(super) async fn browser(&self, actor: Actor) -> Result<Browser, Failure> {
        let mut browser = Browser::new(&self.app, &called());
        if let Some((_, secret)) = self.keys.iter().find(|(known, _)| *known == actor) {
            // A script: no cookie, the key in the header.
            browser.set_header("authorization", &format!("Bearer {secret}"));
            return Ok(browser);
        }
        if let Some((_, email)) = self.people.iter().find(|(known, _)| *known == actor) {
            let signed_in = browser.sign_in(email, PASSWORD).await?;
            if signed_in.status != StatusCode::OK {
                return Err(
                    format!("{} could not sign in: {}", actor.name(), signed_in.code()).into(),
                );
            }
        }
        Ok(browser)
    }
}

/// Gives the person of an actor what the actor holds: the roles and the *No access*, and for an
/// actor that comes with an access key, the key, which is made by its owner with the password asked
/// again. The secret of the key, if there is one.
async fn hold(
    org: &Org<'_>,
    rig: &Rig,
    actor: Actor,
    member: &Member,
    places: &[ProjectId; 3],
    roles: &BTreeMap<String, RoleId>,
) -> Result<Option<String>, Failure> {
    let [parent, target, sibling] = *places;
    let role = |role: StartingRole| roles[role.code()];
    match actor {
        Actor::Nobody | Actor::NoRole | Actor::Exactly(None) => {}
        Actor::ExactlyBoth(first, second) => {
            let only = org
                .role(
                    &format!("Both {} {}", initials(first), initials(second)),
                    &held_exactly_all(&[first, second]),
                )
                .await?;
            org.give_everywhere(member, only.id).await?;
        }
        Actor::Exactly(Some(permission)) => {
            let only = org
                .role(
                    &format!("Exactly {}", permission.code()),
                    &held_exactly(permission),
                )
                .await?;
            org.give_everywhere(member, only.id).await?;
            // A new role sees no field: a route could not be let in for the permission alone. The
            // routes that set fields need *Can change*, and the question of which roles may
            // change a field (M3-F53) needs the field to be seen.
            let level = if SETS_ISSUE_FIELDS.contains(&permission) {
                Some(FieldLevel::CanChange)
            } else if permission == Permission::SeeIssues {
                Some(FieldLevel::CanSee)
            } else {
                None
            };
            if let Some(level) = level {
                for field in Field::ALL {
                    rig.api()
                        .set_field_level(
                            Rig::info(),
                            SetFieldLevel {
                                session_token: org.admin.session.clone(),
                                role: only.id,
                                project: None,
                                issue_type: None,
                                field: (*field).into(),
                                level: Some(level),
                            },
                        )
                        .await
                        .map_err(|error| error.to_string())?;
                }
            }
        }
        Actor::Role(starting) => {
            org.give_everywhere(member, role(starting)).await?;
        }
        Actor::LeadOnParent => {
            org.give(member, role(StartingRole::ProjectLead), parent)
                .await?;
        }
        Actor::LeadOnSiblingOnly => {
            org.give(member, role(StartingRole::ProjectLead), sibling)
                .await?;
        }
        Actor::NoAccessOnTarget => {
            org.give_everywhere(member, role(StartingRole::Viewer))
                .await?;
            org.forbid(member, target).await?;
        }
        Actor::NoAccessUnderLead => {
            org.give_everywhere(member, role(StartingRole::ProjectLead))
                .await?;
            org.forbid(member, target).await?;
        }
        // The agent of the organization belongs to no person: the administrator of the matrix makes
        // it, and the person of this actor never signs in.
        Actor::AgentOfTheOrganization => {
            let role = role(StartingRole::Administrator);
            return Ok(Some(
                super::agent_actor::organization_agents_key(rig, &org.admin, role, target).await?,
            ));
        }
        // An administrator who comes with a key: one that may only see, one for the sibling
        // project (a key made by its owner, with the password asked again), and the key of an
        // agent of theirs that has no work.
        Actor::KeySeeOnly | Actor::KeyForAnotherProject | Actor::AgentWithoutWork => {
            org.give_everywhere(member, role(StartingRole::Administrator))
                .await?;
            return Ok(Some(
                super::agent_actor::a_key(rig, actor, member, sibling).await?,
            ));
        }
    }
    Ok(None)
}
/// What a route that is let through must hold for each actor, besides not being refused: only the
/// list of projects says anything about its content (M2-F27: *a key for A lists only A and below;
/// the trail stops at A*).
fn check_content(
    actor: Actor,
    route: &Operation,
    example: &Example,
    reply: &Reply,
) -> Result<(), String> {
    if example.has(Quirk::SkipsWhatItMayNotChange) {
        return check_what_is_skipped(actor, reply);
    }
    match route.id.as_str() {
        "listProjects" => {
            let names: std::collections::BTreeSet<&str> = reply.body["items"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|item| item["short_name"].as_str())
                .collect();
            let expected = top_of_the_tree(actor);
            if names == expected {
                Ok(())
            } else {
                Err(format!(
                    "lists {names:?}, the actor sees {expected:?} at the top"
                ))
            }
        }
        "getProject" => {
            // The way down to the target: the parent when the actor sees it, nothing when not.
            let trail: Vec<&str> = reply.body["trail"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|step| step["short_name"].as_str())
                .collect();
            let expected: Vec<&str> = everything_seen(actor)
                .into_iter()
                .filter(|name| *name == short_name(Project::Parent))
                .collect();
            if trail == expected {
                Ok(())
            } else {
                Err(format!("the trail is {trail:?}, expected {expected:?}"))
            }
        }
        _ => Ok(()),
    }
}

/// What a route that changes many issues says about the one issue of the example, for the actor: it
/// is left alone when they do not see it or may not change it, and changed when they may.
fn check_what_is_skipped(actor: Actor, reply: &Reply) -> Result<(), String> {
    let held = standing(actor, Where::Target);
    let expected = if !(held.sees() && held.permissions.contains(&Permission::SeeIssues)) {
        Some("not-found")
    } else if !held.permissions.contains(&Permission::ChangeIssues) {
        Some("not-allowed")
    } else {
        None
    };
    // The preview lists `rows`, the change `outcomes`; each holds one entry for the one issue.
    let entry = ["rows", "outcomes"]
        .iter()
        .find_map(|member| reply.body[*member].get(0))
        .ok_or("the answer holds no entry for the issue")?;
    let skipped = entry["skipped"].as_str();
    if skipped == expected {
        Ok(())
    } else {
        Err(format!(
            "the issue is left alone as {skipped:?}, expected {expected:?}"
        ))
    }
}

/// The people who hold exactly the two permissions a route needs (the `AlsoNeeds` quirk).
fn both_actors() -> Vec<Actor> {
    let routes = operations();
    let mut both = Vec::new();
    for example in EXAMPLES {
        let Some(route) = routes.iter().find(|route| route.id == example.operation) else {
            continue;
        };
        if let (Declared::Permission(first), Some(second)) = (route.needs, example.also_needs()) {
            // Two routes may need the same two permissions: one person holds them.
            let actor = Actor::ExactlyBoth(first, second);
            if !both.contains(&actor) {
                both.push(actor);
            }
        }
    }
    both
}

/// Runs every route as every actor; the record of what ran.
pub(super) async fn run(rig: &Rig, actors: &[Actor]) -> Result<Record, Failure> {
    super::declared::every_route_declares(&bb_api::openapi::undeclared_operations())?;
    // AI apps are off in the matrix: the sign-in of an app answers an actor who is let in that apps
    // are off, which is no refusal of a permission (the switch of the assistant no longer decides
    // this, WP-15). Agents are on, so their routes answer by the permissions alone; both start off
    // since migration 59 (COMP-04), and the record was made with agents on.
    rig.set_organization_switch(AI_APPS_ENABLED.definition().key(), false)
        .await?;
    rig.set_organization_switch(AGENTS_ENABLED.definition().key(), true)
        .await?;
    let mut fixture = Fixture::start(rig).await?;
    fixture.agent_reads = actors.contains(&Actor::AgentOfTheOrganization);
    let routes = operations();
    // Besides the actors of the list, each route is run by the person who holds exactly the
    // permission it declares.
    let mut named = actors.to_vec();
    named.push(Actor::Exactly(None));
    let mut record = Record::new(&named);
    let mut browsers = BTreeMap::new();
    for actor in &named {
        browsers.insert(actor.key(), fixture.browser(*actor).await?);
    }
    for permission in Permission::ALL {
        let actor = Actor::Exactly(Some(*permission));
        browsers.insert(actor.key(), fixture.browser(actor).await?);
    }
    for actor in both_actors() {
        browsers.insert(actor.key(), fixture.browser(actor).await?);
    }
    for route in routes {
        let example = EXAMPLES
            .iter()
            .find(|example| example.operation == route.id)
            .ok_or_else(|| {
                format!(
                    "{} {} ({}) has no example request in examples.rs",
                    route.method, route.path, route.id
                )
            })?;
        let mut route_actors = actors.to_vec();
        route_actors.push(Actor::exactly(route.needs, example));
        for actor in &route_actors {
            let browser = browsers
                .get_mut(&actor.key())
                .ok_or("no browser for the actor")?;
            let (method, address, body) = request(&fixture, example, *actor, browser).await?;
            if method != route.method.as_str() {
                return Err(format!(
                    "{}: the example is a {method}, the route a {}",
                    route.id, route.method
                )
                .into());
            }
            let reply = browser.send(method, &address, body).await?;
            let place = || {
                format!(
                    "{} {} as {}: {} {}",
                    route.method,
                    route.path,
                    actor.name(),
                    reply.status,
                    reply.code()
                )
            };
            assert!(!reply.status.is_server_error(), "{}", place());
            let expected = expectation(*actor, route, example);
            let got = seen_for(&reply, example, *actor);
            // A refusal that nothing expects is a failure, not an answer that was let in.
            let refusal = matches!(
                reply.status,
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
            ) && !KNOWN_REFUSALS.contains(&reply.code())
                && !example.answers(reply.code());
            assert!(!refusal, "{}: an unexpected refusal", place());
            let fine = got == expected
                || (expected == Expect::Allowed
                    && example.has(Quirk::NamesAMissingThing)
                    && got == Expect::NotFound);
            assert!(fine, "{}: expected {expected:?}, got {got:?}", place());
            if let (Expect::Allowed, Err(wrong)) =
                (expected, check_content(*actor, route, example, &reply))
            {
                panic!("{}: {wrong}", place());
            }
            if example.has(Quirk::EndsTheSession)
                && expected == Expect::Allowed
                && actor.signed_in()
            {
                browsers.insert(actor.key(), fixture.browser(*actor).await?);
            }
            record.ran(route, *actor, expected);
        }
    }
    Ok(record)
}

#[tokio::test]
async fn sec_01_every_route_answers_every_actor_as_the_permission_table_says() -> TestResult {
    // What the server sends on its own has a database of its own: the routes make a mess of theirs.
    let delivered = std::sync::Mutex::new(Vec::new());
    each_database("sec_matrix_delivery", async |db| {
        let told = super::delivery::run_and_compare(db).await?;
        *delivered
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = told;
        Ok(())
    })
    .await?;
    each_database("sec_matrix_every_route_every_actor", async |db| {
        let rig = Rig::start_with(db, Tries::Unreached).await?;
        let mut record = run(&rig, &actors()).await?;
        record.delivered(
            delivered
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        );
        record.matches_the_repository()?;
        Ok(())
    })
    .await
}
