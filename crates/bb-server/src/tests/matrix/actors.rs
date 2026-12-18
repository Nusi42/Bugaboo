//! The actors of the matrix and what each of them may do, written down by hand from the tables of
//! architecture §7 (*Starting roles*) and ADR-0025 (decisions 3, 6 and 8), not read from the engine:
//! the matrix asks the real server and compares its answer with this table.
//!
//! The fixed list (WP-10): nobody signed in; a person without a role; each starting role for the
//! whole organization; a role on the parent project; a role on a sibling project only; *No access*
//! on the project; an access key with *See only*; an access key for another project. Two more
//! actors are the rule of ADR-0025 decision 6: a *No access* under a lead for the whole
//! organization, who keeps *Decide who has which role* without seeing anything.
//!
//! ```text
//! PARENT ─┬─ TARGET        every example that names a project names TARGET
//!         └─ SIBLING
//! ```

use std::collections::BTreeSet;

use bb_api::permissions::Declared;
use bb_api_words::sec_matrix as words;
use bb_app::access::{Permission, StartingRole};
use bb_core::access::PeopleLevel;
use bb_core::people_kinds::PeopleKind;

use super::examples::Example;

/// The projects of the matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Project {
    /// The parent of the other two.
    Parent,
    /// The project every example that names one is about.
    Target,
    /// Beside the target, inside the same parent.
    Sibling,
}

/// A place a permission is judged at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Where {
    /// The whole organization.
    Organization,
    /// The target project.
    Target,
}

/// Who asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Actor {
    /// Nobody is signed in.
    Nobody,
    /// A person who has no role at all.
    NoRole,
    /// A person with this starting role for the whole organization.
    Role(StartingRole),
    /// A *Project lead* on the parent project, with its sub-projects.
    LeadOnParent,
    /// A *Project lead* on the sibling project only.
    LeadOnSiblingOnly,
    /// A *Viewer* for the whole organization with *No access* on the target.
    NoAccessOnTarget,
    /// A *Project lead* for the whole organization with *No access* on the target: they keep
    /// *Decide who has which role* there and see nothing (ADR-0025, decision 6).
    NoAccessUnderLead,
    /// A person whose only role holds exactly this permission, for the whole organization, and,
    /// for a permission that counts in projects, *See projects* too, which every route that names
    /// a project needs before it says anything else (none: a person with no permission, for the
    /// routes that need none). Every route with a permission is run as the person with exactly
    /// that, so a route cannot ask for more than it declares.
    Exactly(Option<Permission>),
    /// Like `Exactly`, for a route that declares one permission and whose use case needs a second
    /// one on the record it names (the `AlsoNeeds` quirk): the person holds exactly these two.
    ExactlyBoth(Permission, Permission),
    /// An *Administrator* who came with an access key that may only see (WP-09).
    KeySeeOnly,
    /// An *Administrator* who came with an access key for the sibling project (WP-09).
    KeyForAnotherProject,
    /// An *Administrator*'s agent with its key and no work: its person may do everything, and it
    /// may do nothing but read its own record (AI-30, ADR-0029).
    AgentWithoutWork,
    /// An agent of the organization with its key: its role is *Administrator* on the target project
    /// and it has no person (AUTH-08, ADR-0029).
    AgentOfTheOrganization,
}

/// The actors of the matrix, the two with an access key (WP-09) last.
pub(super) fn actors() -> Vec<Actor> {
    let mut all = vec![Actor::Nobody, Actor::NoRole];
    all.extend(StartingRole::ALL.iter().copied().map(Actor::Role));
    all.extend([
        Actor::LeadOnParent,
        Actor::LeadOnSiblingOnly,
        Actor::NoAccessOnTarget,
        Actor::NoAccessUnderLead,
    ]);
    // The agents run apart (`agent_actor.rs`): one more actor in this run would use up the room
    // that the examples have for fields and issue types.
    all.extend(
        Actor::WITH_A_KEY
            .into_iter()
            .filter(|actor| !actor.is_an_agent()),
    );
    all
}

/// The first letters of the words of a permission (`change-working-hours-of-others` is `cwhoo`): the
/// e-mail address and the role of an actor made for two permissions must stay within the longest
/// local part and the longest name they may have.
pub(super) fn initials(permission: Permission) -> String {
    permission
        .code()
        .split('-')
        .filter_map(|word| word.chars().next())
        .collect()
}

impl Actor {
    /// The actors that come with an access key (M2-F27): the key is made by its owner and sent as
    /// `Authorization: Bearer …`.
    pub(super) const WITH_A_KEY: [Self; 4] = [
        Self::KeySeeOnly,
        Self::KeyForAnotherProject,
        Self::AgentWithoutWork,
        Self::AgentOfTheOrganization,
    ];

    /// The actor that holds exactly what a route declares.
    pub(super) fn exactly(declared: Declared, example: &Example) -> Self {
        match declared {
            Declared::Permission(permission) => match example.also_needs() {
                Some(second) => Self::ExactlyBoth(permission, second),
                None => Self::Exactly(Some(permission)),
            },
            Declared::ByRecord => Self::Exactly(example.record_permission()),
            Declared::Public | Declared::SignedIn | Declared::OwnAccount => Self::Exactly(None),
        }
    }

    /// What tells the actors apart, also the ones that share a name in the record.
    pub(super) fn key(self) -> String {
        match self {
            Self::Exactly(Some(permission)) => format!("exactly-{}", permission.code()),
            Self::ExactlyBoth(first, second) => {
                format!("exactly-{}-and-{}", initials(first), initials(second))
            }
            Self::Exactly(None) => "exactly-nothing".to_owned(),
            other => other.name(),
        }
    }

    /// The name in the record of what the matrix covered.
    pub(super) fn name(self) -> String {
        match self {
            Self::Exactly(_) | Self::ExactlyBoth(..) => words::EXACTLY_THE_PERMISSION.to_owned(),
            Self::Nobody => words::NOBODY.to_owned(),
            Self::NoRole => words::NO_ROLE.to_owned(),
            Self::Role(role) => words::role_actor(role.code()),
            Self::LeadOnParent => words::LEAD_ON_PARENT.to_owned(),
            Self::LeadOnSiblingOnly => words::LEAD_ON_SIBLING_ONLY.to_owned(),
            Self::NoAccessOnTarget => words::NO_ACCESS_ON_TARGET.to_owned(),
            Self::NoAccessUnderLead => words::NO_ACCESS_UNDER_LEAD.to_owned(),
            Self::KeySeeOnly => words::KEY_SEE_ONLY.to_owned(),
            Self::KeyForAnotherProject => words::KEY_FOR_ANOTHER_PROJECT.to_owned(),
            Self::AgentWithoutWork => words::AGENT_WITHOUT_WORK.to_owned(),
            Self::AgentOfTheOrganization => words::AGENT_OF_THE_ORGANIZATION.to_owned(),
        }
    }

    /// Whether the actor is an agent: it never reaches what is a person's own.
    pub(super) fn is_an_agent(self) -> bool {
        matches!(self, Self::AgentWithoutWork | Self::AgentOfTheOrganization)
    }

    /// Whether the actor is signed in at all.
    pub(super) fn signed_in(self) -> bool {
        self != Self::Nobody
    }

    /// Whether the actor's key may change anything: only the key that may see, of the two, may
    /// not (what a key does as the person in *My settings*).
    pub(super) fn key_may_change(self) -> bool {
        self != Self::KeySeeOnly
    }

    /// Whether the actor comes with an access key, which never reaches the owner's own sign-in
    /// data (ADR-0025, decision 8).
    pub(super) fn has_a_key(self) -> bool {
        Self::WITH_A_KEY.contains(&self)
    }
}

/// The permissions that count only from a row for the whole organization, from the table of the
/// catalogue in architecture §7 (*Counts: organization*).
const ORGANIZATION_ONLY: [Permission; 10] = [
    Permission::CreateProjects,
    Permission::ManageFields,
    Permission::ManagePeople,
    Permission::ManageInvitations,
    Permission::ManageGroups,
    Permission::ManageRoles,
    Permission::ChangeOrganizationSettings,
    Permission::SeeStatus,
    Permission::DownloadSomeonesData,
    Permission::RemovePeople,
];

/// The permissions no access key keeps, whatever its choice (`NOT_FOR_KEYS`, decisions on
/// access keys and M3-Q6): inviting people, deciding who has which role, changing organization
/// settings, taking over somebody's editing, the work settings, other people's working hours and
/// work times, other people's data, and deleting a version of a document for good stay in the app.
const NOT_FOR_KEYS: [Permission; 19] = [
    Permission::ManageInvitations,
    Permission::ManagePeople,
    Permission::ManageGroups,
    Permission::ManageRoles,
    Permission::DecideRoles,
    Permission::DecideWhatRolesSee,
    Permission::ChangeOrganizationSettings,
    Permission::EditAnyway,
    Permission::ManageIssueTypes,
    Permission::ManageFields,
    Permission::ManageLabels,
    Permission::ManageReleases,
    Permission::ManageVersions,
    Permission::ManageWorkflows,
    Permission::SeeWorkingHoursOfOthers,
    Permission::ChangeWorkingHoursOfOthers,
    Permission::EnterWorkTimesForOthers,
    Permission::DownloadSomeonesData,
    Permission::RemovePeople,
];

/// What an agent of the organization does not get in a project from the role *Administrator*,
/// beside what no key keeps: the settings of the project (kind *Manage*) and agents of its own
/// (ADR-0029; ADR-0025, amendment 2026-12-17).
const NOT_FOR_AGENTS_OF_THE_ORGANIZATION: [Permission; 4] = [
    Permission::ChangeProjectSettings,
    Permission::CreateAgents,
    // Its role may allow these, but no agent changes a document on the routes of the API: it makes
    // a page through a tool (ADR-0029, amendment M11).
    Permission::ChangeDocuments,
    Permission::DeleteDocuments,
];

/// The permissions of the kind *See*, which an access key that may only see keeps (*Kind: See*).
const KIND_SEE: [Permission; 5] = [
    Permission::SeeProjects,
    Permission::SeeIssues,
    Permission::CheckAccess,
    Permission::SeeStatus,
    Permission::SeeDocuments,
];

/// What the person of `Actor::Exactly` holds: the permission, and *See projects* beside it when
/// the permission counts in projects (a route that names a project answers *not found* to a person
/// who does not see it, before it looks at anything else).
pub(super) fn held_exactly(permission: Permission) -> Vec<Permission> {
    held_exactly_all(&[permission])
}

/// Like [`held_exactly`] for several permissions: *See projects* joins them when any of them
/// counts in projects, and *See issues* when any of them acts on an issue the person sees.
pub(super) fn held_exactly_all(permissions: &[Permission]) -> Vec<Permission> {
    let mut held = permissions.to_vec();
    let in_projects = permissions.iter().any(|permission| {
        !ORGANIZATION_ONLY.contains(permission) && *permission != Permission::SeeProjects
    });
    let acts_on_issues = permissions
        .iter()
        .any(|permission| ACTS_ON_ISSUES_SEEN.contains(permission));
    if in_projects && !held.contains(&Permission::SeeProjects) {
        held.push(Permission::SeeProjects);
    }
    if acts_on_issues && !held.contains(&Permission::SeeIssues) {
        held.push(Permission::SeeIssues);
    }
    held
}

/// The permissions that act on an issue the person sees: the person of `Actor::Exactly` holds
/// *See issues* beside them, as they hold *See projects* beside a permission of a project.
const ACTS_ON_ISSUES_SEEN: [Permission; 5] = [
    Permission::ChangeIssues,
    Permission::Comment,
    Permission::ChangeOwnIssues,
    Permission::DeleteIssues,
    Permission::BookTime,
];

/// The permissions whose route sets fields of an issue: a role that is new has no level for any
/// field (everything is hidden), so the person of `Actor::Exactly` gets the level *Can change* for
/// every field, and the route is let in for the permission alone.
pub(super) const SETS_ISSUE_FIELDS: [Permission; 3] = [
    Permission::CreateIssues,
    Permission::ChangeIssues,
    Permission::ChangeOwnIssues,
];

/// The permissions of a starting role, from the table of architecture §7: *Share dashboards*
/// starts with the roles of *Share searches* (ADR-0025, amendment 2026-11-24).
fn role_permissions(role: StartingRole) -> BTreeSet<Permission> {
    let mut held = listed_permissions(role);
    if held.contains(&Permission::ShareSearches) {
        held.insert(Permission::ShareDashboards);
    }
    held.extend(document_permissions(role));
    held
}

/// The permissions of documents a starting role holds, as the table of ADR-0025, amendment
/// 2026-12-04, lists them.
fn document_permissions(role: StartingRole) -> Vec<Permission> {
    use Permission::{ChangeDocuments, DeleteDocuments, ManageVersions, SeeDocuments};
    match role {
        StartingRole::Administrator | StartingRole::ProjectLead => {
            vec![
                SeeDocuments,
                ChangeDocuments,
                DeleteDocuments,
                ManageVersions,
            ]
        }
        StartingRole::TeamMember => vec![SeeDocuments, ChangeDocuments, DeleteDocuments],
        StartingRole::Contributor | StartingRole::Viewer => vec![SeeDocuments],
        StartingRole::Guest | StartingRole::Hr => Vec::new(),
    }
}

/// The permissions of a starting role as the table lists them, *Share dashboards* aside.
fn listed_permissions(role: StartingRole) -> BTreeSet<Permission> {
    use Permission::{
        BookTime, ChangeIssues, ChangeOrganizationSettings, ChangeOwnIssues, ChangeProjectSettings,
        CheckAccess, Comment, CreateAgents, CreateIssues, CreateProjects, CreateSubProjects,
        DecideRoles, DecideWhatRolesSee, DeleteIssues, DownloadSomeonesData, EditAnyway,
        EnterWorkTimesForOthers, ManageFields, ManageGroups, ManageInvitations, ManageIssueTypes,
        ManageLabels, ManagePeople, ManageReleases, ManageRoles, ManageWorkflows, MoveIssues,
        MoveProjects, RemovePeople, SeeIssues, SeeProjects, SeeStatus, ShareSearches,
    };
    match role {
        StartingRole::Administrator => BTreeSet::from([
            SeeProjects,
            CreateProjects,
            CreateSubProjects,
            MoveProjects,
            ChangeProjectSettings,
            SeeIssues,
            CreateIssues,
            ChangeIssues,
            ChangeOwnIssues,
            Comment,
            BookTime,
            CreateAgents,
            DeleteIssues,
            MoveIssues,
            ShareSearches,
            EditAnyway,
            ManageIssueTypes,
            ManageFields,
            ManageLabels,
            ManageReleases,
            ManageWorkflows,
            DecideRoles,
            DecideWhatRolesSee,
            CheckAccess,
            ManagePeople,
            ManageInvitations,
            ManageGroups,
            ManageRoles,
            ChangeOrganizationSettings,
            SeeStatus,
            EnterWorkTimesForOthers,
            DownloadSomeonesData,
            RemovePeople,
        ]),
        StartingRole::ProjectLead => BTreeSet::from([
            SeeProjects,
            CreateSubProjects,
            MoveProjects,
            ChangeProjectSettings,
            SeeIssues,
            CreateIssues,
            ChangeIssues,
            ChangeOwnIssues,
            Comment,
            BookTime,
            CreateAgents,
            DeleteIssues,
            MoveIssues,
            ShareSearches,
            EditAnyway,
            ManageIssueTypes,
            ManageLabels,
            ManageReleases,
            ManageWorkflows,
            DecideRoles,
            DecideWhatRolesSee,
            CheckAccess,
        ]),
        StartingRole::TeamMember => BTreeSet::from([
            SeeProjects,
            SeeIssues,
            CreateIssues,
            ChangeIssues,
            ChangeOwnIssues,
            Comment,
            BookTime,
            CreateAgents,
            DeleteIssues,
            MoveIssues,
            ShareSearches,
        ]),
        StartingRole::Contributor => BTreeSet::from([
            SeeProjects,
            SeeIssues,
            CreateIssues,
            ChangeOwnIssues,
            Comment,
            BookTime,
            ShareSearches,
        ]),
        StartingRole::Viewer => BTreeSet::from([SeeProjects, SeeIssues, ShareSearches]),
        StartingRole::Guest => {
            BTreeSet::from([SeeProjects, CreateIssues, ChangeOwnIssues, Comment])
        }
        StartingRole::Hr => BTreeSet::from(bb_policy::OF_WORKING_HOURS),
    }
}

/// What an actor holds at a place: the permissions that count there, and whether they know the
/// project exists (they see it, or they keep *Decide who has which role* there).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Standing {
    pub(super) permissions: BTreeSet<Permission>,
    pub(super) knows: bool,
}

impl Standing {
    fn of(permissions: BTreeSet<Permission>) -> Self {
        let knows = permissions.contains(&Permission::SeeProjects)
            || permissions.contains(&Permission::DecideRoles);
        Self { permissions, knows }
    }

    fn nothing() -> Self {
        Self::of(BTreeSet::new())
    }

    /// Whether they see the project (and what is in it).
    pub(super) fn sees(&self) -> bool {
        self.permissions.contains(&Permission::SeeProjects)
    }
}

/// The permissions of a role for the whole organization at a place: at the organization, all of
/// them; in a project, those that count in projects.
fn given_everywhere(role: StartingRole, at: Where) -> BTreeSet<Permission> {
    let all = role_permissions(role);
    match at {
        Where::Organization => all,
        Where::Target => all
            .into_iter()
            .filter(|permission| !ORGANIZATION_ONLY.contains(permission))
            .collect(),
    }
}

/// What the actor holds at the place.
/// Whether the actor holds the permission in at least one project, wherever it is: at the target,
/// for the whole organization, or only on the sibling project (a *Project lead* there).
pub(super) fn holds_in_some_project(actor: Actor, permission: Permission) -> bool {
    [Where::Target, Where::Organization]
        .into_iter()
        .any(|at| standing(actor, at).permissions.contains(&permission))
        || (actor == Actor::LeadOnSiblingOnly
            && role_permissions(StartingRole::ProjectLead).contains(&permission))
}

pub(super) fn standing(actor: Actor, at: Where) -> Standing {
    match actor {
        // Nobody, a person without a role, a role on a sibling project only, and a key for the
        // sibling project (it counts there and below, and nowhere else, not even for the whole
        // organization, ADR-0025 decision 8): nothing at the organization and at the target.
        Actor::Nobody
        | Actor::NoRole
        | Actor::Exactly(None)
        | Actor::LeadOnSiblingOnly
        | Actor::KeyForAnotherProject
        | Actor::AgentWithoutWork => Standing::nothing(),
        // The one permission, for the whole organization: at a project it counts only when it
        // counts in projects.
        Actor::Exactly(Some(permission)) => match at {
            Where::Target if ORGANIZATION_ONLY.contains(&permission) => Standing::nothing(),
            _ => Standing::of(held_exactly(permission).into_iter().collect()),
        },
        Actor::ExactlyBoth(first, second) => {
            Standing::of(held_exactly_all(&[first, second]).into_iter().collect())
        }
        Actor::Role(role) => Standing::of(given_everywhere(role, at)),
        // A role on a project counts in the project and below, and gives nothing for the whole
        // organization (organization permissions count only from a row for the whole organization).
        Actor::LeadOnParent => match at {
            Where::Organization => Standing::nothing(),
            Where::Target => Standing::of(
                role_permissions(StartingRole::ProjectLead)
                    .into_iter()
                    .filter(|permission| !ORGANIZATION_ONLY.contains(permission))
                    .collect(),
            ),
        },
        Actor::NoAccessOnTarget => match at {
            Where::Organization => Standing::of(given_everywhere(StartingRole::Viewer, at)),
            Where::Target => Standing::nothing(),
        },
        // The row above the *No access* keeps *Decide who has which role* only.
        Actor::NoAccessUnderLead => match at {
            Where::Organization => Standing::of(given_everywhere(StartingRole::ProjectLead, at)),
            Where::Target => Standing::of(BTreeSet::from([Permission::DecideRoles])),
        },
        // Its role counts in its projects and nowhere else.
        Actor::AgentOfTheOrganization => match at {
            Where::Organization => Standing::nothing(),
            Where::Target => Standing::of(
                given_everywhere(StartingRole::Administrator, at)
                    .into_iter()
                    .filter(|permission| {
                        !NOT_FOR_KEYS.contains(permission)
                            && !NOT_FOR_AGENTS_OF_THE_ORGANIZATION.contains(permission)
                    })
                    .collect(),
            ),
        },
        // An *Administrator* narrowed to the permissions of kind *See* (WP-09).
        Actor::KeySeeOnly => Standing::of(
            given_everywhere(StartingRole::Administrator, at)
                .into_iter()
                .filter(|permission| {
                    KIND_SEE.contains(permission) && !NOT_FOR_KEYS.contains(permission)
                })
                .collect(),
        ),
    }
}

/// How the actor is shown the administrator of the matrix, who has a role in every project, as
/// people of the kind *Work times*: the most open level the actor has in any project, from the
/// table of architecture §7 (*Starting roles*, *Who sees people*). A person with no role in any
/// project sees nobody (ADR-0030, amendment M8).
pub(super) fn work_times_level(actor: Actor) -> PeopleLevel {
    let of = |role: StartingRole| role.people_level(PeopleKind::WorkTimes);
    match actor {
        Actor::Role(role) => of(role),
        // *No access* on the target leaves the role in the other projects.
        Actor::NoAccessOnTarget => of(StartingRole::Viewer),
        Actor::NoAccessUnderLead | Actor::LeadOnParent | Actor::LeadOnSiblingOnly => {
            of(StartingRole::ProjectLead)
        }
        Actor::KeySeeOnly | Actor::AgentOfTheOrganization => of(StartingRole::Administrator),
        Actor::Nobody
        | Actor::NoRole
        | Actor::Exactly(_)
        | Actor::ExactlyBoth(..)
        | Actor::KeyForAnotherProject
        | Actor::AgentWithoutWork => PeopleLevel::Hidden,
    }
}

/// Which projects the actor sees, in the order of the tree.
pub(super) fn sees(actor: Actor, project: Project) -> bool {
    match actor {
        Actor::Nobody | Actor::NoRole | Actor::AgentWithoutWork | Actor::KeyForAnotherProject => {
            // A key for the sibling project sees the sibling project (and below).
            actor == Actor::KeyForAnotherProject && project == Project::Sibling
        }
        Actor::Exactly(permission) => permission
            .is_some_and(|permission| held_exactly(permission).contains(&Permission::SeeProjects)),
        Actor::ExactlyBoth(first, second) => {
            held_exactly_all(&[first, second]).contains(&Permission::SeeProjects)
        }
        // *HR* gives no work in projects and sees none (ADR-0035, decision 8).
        Actor::Role(role) => role_permissions(role).contains(&Permission::SeeProjects),
        Actor::LeadOnParent | Actor::KeySeeOnly => true,
        Actor::LeadOnSiblingOnly => project == Project::Sibling,
        Actor::AgentOfTheOrganization => project == Project::Target,
        Actor::NoAccessOnTarget | Actor::NoAccessUnderLead => project != Project::Target,
    }
}

/// The short names of the projects at the top of the tree as the actor sees it: the parent, or,
/// when the parent is hidden, the projects whose parent is.
pub(super) fn top_of_the_tree(actor: Actor) -> BTreeSet<&'static str> {
    if sees(actor, Project::Parent) {
        return BTreeSet::from([short_name(Project::Parent)]);
    }
    [Project::Target, Project::Sibling]
        .into_iter()
        .filter(|project| sees(actor, *project))
        .map(short_name)
        .collect()
}

/// Every project the actor sees.
pub(super) fn everything_seen(actor: Actor) -> BTreeSet<&'static str> {
    [Project::Parent, Project::Target, Project::Sibling]
        .into_iter()
        .filter(|project| sees(actor, *project))
        .map(short_name)
        .collect()
}

/// The short name of a project of the matrix.
pub(super) const fn short_name(project: Project) -> &'static str {
    match project {
        Project::Parent => "PARENT",
        Project::Target => "TARGET",
        Project::Sibling => "SIBLING",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_of_the_matrix_is_the_table_of_the_starting_roles() {
        for role in StartingRole::ALL.iter().copied() {
            let in_the_code: BTreeSet<Permission> = role.permissions().into_iter().collect();
            assert_eq!(role_permissions(role), in_the_code, "{}", role.code());
        }
    }

    #[test]
    fn what_no_key_keeps_is_the_list_of_the_code() {
        let in_the_code: BTreeSet<Permission> = bb_policy::NOT_FOR_KEYS.iter().copied().collect();
        assert_eq!(
            NOT_FOR_KEYS.into_iter().collect::<BTreeSet<_>>(),
            in_the_code
        );
    }

    #[test]
    fn the_actors_are_named_once_and_the_two_with_a_key_are_among_them() {
        let names: BTreeSet<String> = actors().into_iter().map(Actor::name).collect();
        assert_eq!(names.len(), actors().len());
        // The agents run apart from the record of the matrix (`agent_actor.rs`).
        for keyed in Actor::WITH_A_KEY
            .into_iter()
            .filter(|actor| !actor.is_an_agent())
        {
            assert!(actors().contains(&keyed));
            assert!(keyed.has_a_key() && names.contains(&keyed.name()));
        }
    }

    #[test]
    fn the_actors_are_the_ones_the_words_crate_names() {
        let names: BTreeSet<String> = actors()
            .into_iter()
            .chain([Actor::Exactly(None)])
            .map(Actor::name)
            .collect();
        let roles = StartingRole::ALL
            .iter()
            .map(|role| words::role_actor(role.code()));
        let expected: BTreeSet<String> = words::FIXED_ACTORS
            .iter()
            .chain(&words::KEY_ACTORS)
            .map(|name| (*name).to_owned())
            .chain(roles)
            .collect();
        assert_eq!(names, expected);
    }

    #[test]
    fn a_key_never_keeps_what_stays_in_the_app() {
        // `Everything I can do` would still not manage roles; the see-only key keeps five. *See
        // documents* is of kind *See* and not among what no key holds (ADR-0025, amendment
        // 2026-12-04): a key reads documents with its person's rights, as the tools do (ADR-0051,
        // decision 13).
        let seen = standing(Actor::KeySeeOnly, Where::Organization).permissions;
        assert_eq!(
            seen,
            BTreeSet::from([
                Permission::SeeProjects,
                Permission::SeeIssues,
                Permission::CheckAccess,
                Permission::SeeStatus,
                Permission::SeeDocuments
            ])
        );
        assert!(
            NOT_FOR_KEYS
                .iter()
                .all(|permission| !seen.contains(permission))
        );
    }

    #[test]
    fn a_role_for_the_whole_organization_counts_organization_permissions_only_at_the_organization()
    {
        let admin = Actor::Role(StartingRole::Administrator);
        assert!(
            standing(admin, Where::Organization)
                .permissions
                .contains(&Permission::ManageRoles)
        );
        assert!(
            !standing(admin, Where::Target)
                .permissions
                .contains(&Permission::ManageRoles)
        );
        assert!(
            standing(admin, Where::Target)
                .permissions
                .contains(&Permission::MoveProjects)
        );
    }

    #[test]
    fn what_each_actor_sees_of_the_tree() {
        assert_eq!(top_of_the_tree(Actor::NoRole), BTreeSet::new());
        assert_eq!(
            top_of_the_tree(Actor::LeadOnSiblingOnly),
            BTreeSet::from(["SIBLING"])
        );
        assert_eq!(
            top_of_the_tree(Actor::NoAccessOnTarget),
            BTreeSet::from(["PARENT"])
        );
        assert_eq!(
            everything_seen(Actor::NoAccessUnderLead),
            BTreeSet::from(["PARENT", "SIBLING"])
        );
        assert_eq!(
            everything_seen(Actor::KeyForAnotherProject),
            BTreeSet::from(["SIBLING"])
        );
        assert_eq!(
            top_of_the_tree(Actor::KeyForAnotherProject),
            BTreeSet::from(["SIBLING"])
        );
        assert_eq!(everything_seen(Actor::Role(StartingRole::Guest)).len(), 3);
    }

    #[test]
    fn a_lead_under_a_no_access_keeps_deciding_roles_and_sees_nothing() {
        let kept = standing(Actor::NoAccessUnderLead, Where::Target);
        assert!(kept.knows && !kept.sees());
        assert_eq!(kept.permissions, BTreeSet::from([Permission::DecideRoles]));
    }
}
