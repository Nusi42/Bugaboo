//! The agents of the organization (AUTH-08, ADR-0029): an administrator makes one and changes it
//! here; pausing, resuming and stopping are the one use case of every agent (`change_agent`), and
//! its keys are the keys of every agent (`create_access_key`).
//!
//! The rules that hold here:
//! - only a person with *Change organization settings*, in a session, makes or changes one;
//! - its role is held to the rule of a row of *Who has which role*: nobody gives it a role they
//!   could not give to a person in the same projects (ADR-0025, decision 6), and whoever makes a
//!   key of it must hold the role there too, because the key lets its holder do what the role
//!   allows;
//! - putting it into a group is held to the rule of putting a person there, and so is whatever
//!   lets it do more while it is in a group: a wider role, more projects, a key, a resume.

use std::collections::BTreeSet;

use bb_core::ErrorCode;
use bb_core::access::Assignment;
use bb_core::agent::{
    Agent, AgentOwner, AgentState, DEFAULT_CHANGES_OF_AN_IMPORT, MAX_PURPOSE_CHARS,
    MOST_CHANGES_OF_AN_IMPORT, MOST_GROUPS_OF_AN_AGENT, MOST_PROJECTS_OF_AN_AGENT,
};
use bb_core::event::{FieldChange, RecordKind};
use bb_core::id::{AgentId, GroupId, ProjectId, RoleId, UserId};
use bb_core::sign_in::SecurityAction;
use bb_policy::guards::Refusal;
use bb_policy::{Authorized, PeopleContext, Permission, Place};
use serde_json::{Value, json};

use super::manage::{agent, counted, stale_agent};
use super::plan::{CREATING_STOPS, blank_agent, insert_agents};
use super::store::AgentPlaces;
use super::types::{
    AgentQuery, AgentView, ChangeAgentOfTheOrganization, CreateAgentOfTheOrganization,
    OrganizationPart, WantedAgent,
};
use crate::access::{Actor, ensure_may_give_in, held_in};
use crate::auth::{AppError, AuthStore, Ctx, Stops, change_failed, entity, internal, set_to};
use crate::input::{clean_name, clean_text};
use crate::member::agent as member;
use crate::people::GroupView;
use crate::roles::RoleRef;

/// What an administrator asked of an agent of the organization, checked.
struct Checked {
    name: String,
    purpose: String,
    role: RoleId,
    places: AgentPlaces,
    changes_a_minute: i64,
    changes_of_an_import: i64,
}

/// Refuses, inside a change and after the policy lock, a role that `giver` could not give to a
/// person in each of these projects.
async fn ensure_may_give_at<S: AuthStore>(
    transaction: &mut S::Transaction,
    giver: UserId,
    agent: AgentId,
    role: RoleId,
    projects: &BTreeSet<ProjectId>,
) -> Result<(), S::Error> {
    for project in projects {
        let row = Assignment::of_agent(agent, role, *project).map_err(|_| S::aborted())?;
        ensure_may_give_in::<S>(transaction, giver, &row).await?;
    }
    Ok(())
}

/// The same in the projects where the agent works now: for a role that takes the place of a deleted
/// one, and for a new key.
///
/// # Errors
/// [`bb_policy::guards::Refusal::TooMuch`] (as the error of the store), or the error of the store.
pub(crate) async fn ensure_may_give_to_agent_in<S: AuthStore>(
    transaction: &mut S::Transaction,
    giver: UserId,
    agent: AgentId,
    role: RoleId,
) -> Result<(), S::Error> {
    let places = S::agent_places_in(transaction, vec![agent])
        .await?
        .remove(&agent)
        .unwrap_or_default();
    ensure_may_give_at::<S>(transaction, giver, agent, role, &places.projects).await
}

/// Refuses, inside a change and after the policy lock, groups that `giver` could not put a person
/// into: they need *Manage groups* and the right to give each row of each group.
async fn ensure_may_give_groups_in<S: AuthStore>(
    transaction: &mut S::Transaction,
    giver: UserId,
    groups: Vec<GroupId>,
) -> Result<(), S::Error> {
    if groups.is_empty() {
        return Ok(());
    }
    let held = held_in::<S>(transaction, giver, Place::Organization).await?;
    if !held.allows(Permission::ManageGroups) {
        return Err(S::refused(Refusal::TooMuch));
    }
    for group in groups {
        for row in S::assignments_of_group_in(transaction, group).await? {
            ensure_may_give_in::<S>(transaction, giver, &row).await?;
        }
    }
    Ok(())
}

/// Refuses, inside a change, a new key of `agent`, or letting it work again, by a person who could
/// not give it all it holds as it is stored now: its role in its projects and its groups. Nothing
/// is asked for the agent of a person.
///
/// # Errors
/// As [`ensure_may_give_to_agent_in`].
pub(crate) async fn ensure_may_give_what_it_holds_in<S: AuthStore>(
    transaction: &mut S::Transaction,
    giver: UserId,
    agent: AgentId,
) -> Result<(), S::Error> {
    let Some(found) = S::agent_in(transaction, agent).await? else {
        return Err(S::aborted());
    };
    if found.owner() != AgentOwner::Organization {
        return Ok(());
    }
    S::lock_policy(transaction).await?;
    let places = S::agent_places_in(transaction, vec![agent])
        .await?
        .remove(&agent)
        .unwrap_or_default();
    if let Some(role) = found.role {
        ensure_may_give_at::<S>(transaction, giver, agent, role, &places.projects).await?;
    }
    ensure_may_give_groups_in::<S>(transaction, giver, places.groups.into_iter().collect()).await
}

/// Whether an agent does more than before: a new one, another role, or a project it did not have.
/// In a group, that is like putting it into the group again.
fn widens(
    before: Option<(&Agent, &AgentPlaces)>,
    role: Option<RoleId>,
    places: &AgentPlaces,
) -> bool {
    before.is_none_or(|(was, at)| was.role != role || !places.projects.is_subset(&at.projects))
}

/// Refuses, inside a change, what the giver may not give: the role in the projects when either
/// changed, and the groups that are new, as for a person who is put there; all its groups when it
/// does more than before.
async fn ensure_may_give_all<S: AuthStore>(
    transaction: &mut S::Transaction,
    giver: UserId,
    agent: &Agent,
    places: &AgentPlaces,
    before: Option<(&Agent, &AgentPlaces)>,
) -> Result<(), S::Error> {
    S::lock_policy(transaction).await?;
    let wider = widens(before, agent.role, places);
    if let (true, Some(role)) = (wider, agent.role) {
        ensure_may_give_at::<S>(transaction, giver, agent.id, role, &places.projects).await?;
    }
    let groups = places
        .groups
        .iter()
        .filter(|group| wider || !before.is_some_and(|(_, at)| at.groups.contains(group)))
        .copied()
        .collect();
    ensure_may_give_groups_in::<S>(transaction, giver, groups).await
}

/// The IDs of a set as an event writes them.
fn ids<T: ToString>(set: &BTreeSet<T>) -> Value {
    json!(set.iter().map(ToString::to_string).collect::<Vec<_>>())
}

/// What an event says of an agent of the organization, member by member.
fn members_of(agent: &Agent, places: &AgentPlaces) -> [(&'static str, Value); 7] {
    [
        (member::NAME, json!(agent.name)),
        (member::PURPOSE, json!(agent.purpose)),
        (member::ROLE, json!(agent.role.map(|role| role.to_string()))),
        (member::PROJECTS, ids(&places.projects)),
        (member::GROUPS, ids(&places.groups)),
        (member::CHANGES_A_MINUTE, json!(agent.changes_a_minute)),
        (
            member::CHANGES_OF_AN_IMPORT,
            json!(agent.changes_of_an_import),
        ),
    ]
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The signed-in person, when they may make and change agents of the organization.
    async fn agent_administrator(&self, session_token: &str) -> Result<Actor, AppError> {
        let actor = Actor {
            person: self.active(session_token).await?.person,
            key: None,
        };
        self.require(
            &actor,
            Permission::ChangeOrganizationSettings,
            Place::Organization,
        )
        .await?;
        Ok(actor)
    }

    /// Checks what an administrator asks of an agent: a role, projects and groups that are there
    /// and that they may know, and numbers within what the organization allows. `before` is the
    /// agent and where it works now: *Manage groups* is needed when its groups change, and when an
    /// agent in a group does more than before.
    async fn check_agent(
        &self,
        actor: &Actor,
        wanted: WantedAgent,
        before: Option<(&Agent, &AgentPlaces)>,
    ) -> Result<Checked, AppError> {
        let places = AgentPlaces {
            projects: wanted.projects.into_iter().collect(),
            groups: wanted.groups.into_iter().collect(),
        };
        if places.projects.is_empty()
            || places.projects.len() > MOST_PROJECTS_OF_AN_AGENT
            || places.groups.len() > MOST_GROUPS_OF_AN_AGENT
        {
            return Err(ErrorCode::InvalidRequest.into());
        }
        let most = self.agent_maximums().await?.changes_a_minute;
        let changes_a_minute = match (wanted.changes_a_minute, before) {
            (Some(changes), _) => changes,
            (None, Some((agent, _))) => agent.changes_a_minute,
            (None, None) => self.starting_limits().await?.changes_a_minute,
        };
        let changes_of_an_import = wanted
            .changes_of_an_import
            .or_else(|| before.and_then(|(agent, _)| agent.changes_of_an_import))
            .unwrap_or(DEFAULT_CHANGES_OF_AN_IMPORT);
        // A limit above a maximum that was lowered since stands until somebody changes it, like the
        // limit of every agent.
        let kept = before.is_some_and(|(agent, _)| agent.changes_a_minute == changes_a_minute);
        if !(kept || (1..=most).contains(&changes_a_minute))
            || !(1..=MOST_CHANGES_OF_AN_IMPORT).contains(&changes_of_an_import)
        {
            return Err(ErrorCode::InvalidRequest.into());
        }
        let role = self.role_or_missing(wanted.role).await?.role.id;
        let projects: Vec<ProjectId> = places.projects.iter().copied().collect();
        self.ensure_projects_known(actor, &projects).await?;
        let none = BTreeSet::new();
        let held = before.map_or(&none, |(_, at)| &at.groups);
        let wider = widens(before, Some(role), &places);
        if places.groups != *held || (wider && !places.groups.is_empty()) {
            self.require(actor, Permission::ManageGroups, Place::Organization)
                .await?;
            for group in places.groups.difference(held) {
                self.group_view(*group).await?;
            }
        }
        Ok(Checked {
            name: clean_name(&wanted.name)?,
            purpose: clean_text(&wanted.purpose, MAX_PURPOSE_CHARS)?,
            role,
            places,
            changes_a_minute,
            changes_of_an_import,
        })
    }

    /// What the page says of these agents beyond what every agent has, one for each, read together
    /// (PERF-N1): nothing for the agent of a person.
    pub(super) async fn organization_parts(
        &self,
        viewer: &Actor,
        agents: &[Agent],
    ) -> Result<Vec<Option<OrganizationPart>>, AppError> {
        let failed = |error| internal::<S>(&error);
        let ids: Vec<AgentId> = agents
            .iter()
            .filter(|agent| agent.owner() == AgentOwner::Organization)
            .map(|agent| agent.id)
            .collect();
        if ids.is_empty() {
            return Ok(agents.iter().map(|_| None).collect());
        }
        let mut places = self.store().agent_places(ids).await.map_err(failed)?;
        let roles = self.store().roles().await.map_err(failed)?;
        let groups = self.store().groups().await.map_err(failed)?;
        let mut parts = Vec::with_capacity(agents.len());
        for agent in agents {
            if agent.owner() != AgentOwner::Organization {
                parts.push(None);
                continue;
            }
            let at = places.remove(&agent.id).unwrap_or_default();
            let role = roles.iter().find(|found| Some(found.role.id) == agent.role);
            let mut projects = Vec::with_capacity(at.projects.len());
            for project in &at.projects {
                projects.push(self.project_label(viewer, *project).await?);
            }
            parts.push(Some(OrganizationPart {
                purpose: agent.purpose.clone().unwrap_or_default(),
                role: role.map(|found| RoleRef {
                    id: found.role.id,
                    name: found.role.name.clone(),
                }),
                not_given: role.map_or_else(Vec::new, |found| {
                    found
                        .permissions
                        .iter()
                        .copied()
                        .filter(|permission| !permission.kept_by_agent_of(AgentOwner::Organization))
                        .collect()
                }),
                projects,
                groups: groups
                    .iter()
                    .filter(|group| at.groups.contains(&group.id))
                    .map(GroupView::from)
                    .collect(),
                changes_of_an_import: agent
                    .changes_of_an_import
                    .unwrap_or(DEFAULT_CHANGES_OF_AN_IMPORT),
                made_by: self.administrator_of(viewer, agent.made_by).await?,
                changed_by: match agent.changed_by {
                    Some(person) => Some(self.administrator_of(viewer, person).await?),
                    None => None,
                },
            }));
        }
        Ok(parts)
    }

    /// An administrator who made or changed an agent, as the viewer may see them.
    async fn administrator_of(
        &self,
        viewer: &Actor,
        person: UserId,
    ) -> Result<bb_policy::PersonRef, AppError> {
        let held = self.evaluation_of(viewer, Place::Organization).await?;
        self.person_ref(
            &held,
            bb_core::people_kinds::PeopleKind::LastChangedBy,
            PeopleContext::Management,
            person,
        )
        .await
    }
}

/// Makes an agent of the organization. It starts *Active*, without a key and without any switch on.
///
/// # Errors
/// `access.forbidden` without *Change organization settings* (and *Manage groups* when it goes into
/// a group), `resource.not-found` for a role, a project or a group that is not there,
/// `request.invalid` for a name, a text or a number that cannot be used, no project or too many
/// agents, `name.taken`, `access.too-much` for a role the person could not give to a person.
pub async fn create_agent_of_the_organization<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: CreateAgentOfTheOrganization,
) -> Result<Authorized<AgentView>, AppError> {
    let actor = ctx.agent_administrator(&input.session_token).await?;
    let person = actor.person.id;
    let checked = ctx.check_agent(&actor, input.wanted, None).await?;
    let limits = ctx.starting_limits().await?;
    let mut made = blank_agent(ctx, person, AgentOwner::Organization, checked.name, limits);
    made.purpose = Some(checked.purpose);
    made.role = Some(checked.role);
    made.changes_a_minute = checked.changes_a_minute;
    made.changes_of_an_import = Some(checked.changes_of_an_import);
    let mut changes: Vec<FieldChange> = members_of(&made, &checked.places)
        .into_iter()
        .map(|(field, value)| set_to(field, value))
        .collect();
    changes.push(set_to(member::STATE, json!(made.state.code())));
    changes.push(set_to(bb_core::version::FIELD, json!(made.version)));
    let event = ctx.event(
        crate::auth::by(person),
        entity(RecordKind::Agent, made.id),
        changes,
    )?;
    let (to_store, places) = (made.clone(), checked.places);
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                ensure_may_give_all::<S>(transaction, person, &to_store, &places, None).await?;
                insert_agents::<S>(
                    transaction,
                    AgentOwner::Organization,
                    std::slice::from_ref(&to_store),
                )
                .await?;
                S::set_agent_places(transaction, to_store.id, &places).await
            })
        })
        .await
        .map_err(|error| change_failed::<S>(&error, CREATING_STOPS))?;
    ctx.note(
        SecurityAction::OrganizationAgentCreated,
        Some(person),
        Some(entity(RecordKind::Agent, made.id)),
    )
    .await;
    agent(
        ctx,
        AgentQuery {
            session_token: input.session_token,
            id: made.id,
        },
    )
    .await
}

/// Changes an agent of the organization: its name, what it is for, its role, its projects and
/// groups, and its limits. What it may do counts from its next request.
///
/// # Errors
/// As [`create_agent_of_the_organization`]; `resource.not-found` for an agent that is not the
/// organization's, `request.invalid` for a stopped agent, `edit.version-changed` when it changed
/// meanwhile.
pub async fn change_agent_of_the_organization<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ChangeAgentOfTheOrganization,
) -> Result<Authorized<AgentView>, AppError> {
    let actor = ctx.agent_administrator(&input.session_token).await?;
    let person = actor.person.id;
    let found = ctx
        .agent_to_handle(person, true, input.id)
        .await?
        .organizations()
        .ok_or(AppError::Refused(ErrorCode::NotFound))?;
    if found.state == AgentState::Stopped {
        return Err(ErrorCode::InvalidRequest.into());
    }
    if found.version != input.version {
        return Err(stale_agent(person, found.id));
    }
    let at = ctx
        .store()
        .agent_places(vec![found.id])
        .await
        .map_err(|error| internal::<S>(&error))?
        .remove(&found.id)
        .unwrap_or_default();
    let checked = ctx
        .check_agent(&actor, input.wanted, Some((&found, &at)))
        .await?;
    let places = checked.places;
    let changed = Agent {
        name: checked.name,
        purpose: Some(checked.purpose),
        role: Some(checked.role),
        changes_a_minute: checked.changes_a_minute,
        changes_of_an_import: Some(checked.changes_of_an_import),
        changed_by: Some(person),
        ..found.clone()
    };
    let differences: Vec<FieldChange> = members_of(&found, &at)
        .into_iter()
        .zip(members_of(&changed, &places))
        .filter(|((_, before), (_, after))| before != after)
        .map(|((field, before), (_, after))| FieldChange {
            field: field.to_owned(),
            before: Some(before),
            after: Some(after),
        })
        .collect();
    let id = found.id;
    if differences.is_empty() {
        return agent(
            ctx,
            AgentQuery {
                session_token: input.session_token,
                id,
            },
        )
        .await;
    }
    let event = counted(ctx, person, id, differences, found.version)?;
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                let before = Some((&found, &at));
                ensure_may_give_all::<S>(transaction, person, &changed, &places, before).await?;
                if !S::change_agent_of_the_organization(transaction, &changed).await? {
                    return Err(S::aborted());
                }
                S::set_agent_places(transaction, id, &places).await
            })
        })
        .await
        .map_err(|error| {
            change_failed::<S>(
                &error,
                Stops::new(ErrorCode::VersionChanged, ErrorCode::NameTaken),
            )
            .about(&entity(RecordKind::Agent, id), Place::Organization, person)
        })?;
    ctx.note(
        SecurityAction::OrganizationAgentChanged,
        Some(person),
        Some(entity(RecordKind::Agent, id)),
    )
    .await;
    agent(
        ctx,
        AgentQuery {
            session_token: input.session_token,
            id,
        },
    )
    .await
}
