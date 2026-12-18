//! Roles, who has which role, field levels and *Check access* (SEC-02, SEC-03, SEC-04, SEC-08,
//! PRIV-12, ADR-0025).
//!
//! Every change asks the engine first, is held to the two rules of ADR-0025 decision 6 (nobody
//! locks the organization out, nobody gives what they do not have), writes its domain event and a
//! security-log entry, and every answer leaves as `Authorized<T>`.

mod assignments;
mod check;
mod copy;
mod levels;
mod replace;
mod screens;
mod types;

use bb_core::version::Version;
use std::collections::BTreeSet;

use bb_core::ErrorCode;
use bb_core::access::{FieldLevel, PeopleLevel, Role};
use bb_core::event::{FieldChange, RecordKind};
use bb_core::fields::{Field, FieldKey};
use bb_core::id::{RoleId, UserId};
use bb_core::names::is_new_or_changed;
use bb_core::people_kinds::PeopleKind;
use bb_core::sign_in::SecurityAction;
use bb_core::technical::TechnicalName;
use bb_core::version::{FIRST_VERSION, counted_up, next};
use bb_policy::guards::{Refusal, ensure_a_manager_remains, ensure_no_escalation};
use bb_policy::{Authorized, Evaluation, Permission, Place, StartingRole};
use serde_json::json;

pub use assignments::{assign_role, assignments, remove_assignment};
pub use check::*;
pub use copy::{CopyRole, copy_role};
pub use levels::{role_levels, set_level};
pub use screens::{
    PermissionCatalogue, PermissionView, PermissionsQuery, RoleDetail, RoleQuery,
    assignment_choices, permissions, role,
};
pub use types::*;

use crate::access::{RoleRecord, held_in};
use crate::agents::{
    ensure_may_give_agent_in, ensure_may_give_its_agents_in, take_role_from_agents_in,
    working_agents_with_role_in,
};
use crate::auth::{
    AppError, AuthStore, Ctx, Done, Stops, by, change_failed, changed, entity, internal, set_to,
};
use crate::input::clean_name;
use crate::member;
use crate::projects::Why;

/// The keys of the permissions in a set: what an event and a view say.
fn keys(permissions: &BTreeSet<Permission>) -> Vec<&'static str> {
    permissions
        .iter()
        .map(|permission| permission.code())
        .collect()
}

fn view(record: &RoleRecord) -> RoleView {
    RoleView {
        id: record.role.id,
        name: record.role.name.clone(),
        starting: record
            .role
            .starting
            .as_ref()
            .map(|key| key.as_str().to_owned()),
        position: record.role.position,
        two_step: record.role.two_step,
        version: record.role.version,
        permissions: record.permissions.iter().copied().collect(),
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The role, or `resource.not-found`.
    pub(crate) async fn role_or_missing(&self, id: RoleId) -> Result<RoleRecord, AppError> {
        self.store()
            .role(id)
            .await
            .map_err(|error| internal::<S>(&error))?
            .ok_or(AppError::Refused(ErrorCode::NotFound))
    }

    /// A new custom role, not stored yet, put last in the order of the roles.
    pub(super) async fn new_role(&self, name: String, two_step: bool) -> Result<Role, AppError> {
        self.refuse_a_persons_handle(&name).await?;
        let position = self
            .store()
            .roles()
            .await
            .map_err(|error| internal::<S>(&error))?
            .iter()
            .map(|record| record.role.position)
            .max()
            .map_or(0, |last| last.saturating_add(1));
        Ok(Role {
            id: RoleId::generate(&mut self.ids())
                .map_err(|error| AppError::Internal(error.to_string()))?,
            name,
            starting: None,
            position,
            two_step,
            version: FIRST_VERSION,
        })
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The role as a name in a sentence, or `resource.not-found` for a role that is gone (a row
    /// that names a role the store does not have was read between two changes).
    pub(crate) async fn role_ref(&self, id: RoleId) -> Result<RoleRef, AppError> {
        Ok(RoleRef {
            id,
            name: self.role_or_missing(id).await?.role.name,
        })
    }
}

/// The permissions as a set; a permission named twice counts once.
fn set_of(permissions: &[Permission]) -> BTreeSet<Permission> {
    permissions.iter().copied().collect()
}

/// Creates a role. A new role has no field levels and no people levels: everything is hidden until
/// somebody decides otherwise (default deny).
///
/// # Errors
/// `access.forbidden` without *Manage roles*, `request.invalid` for a name that cannot be one,
/// `name.taken` when another role has the name or a person has or had it as a handle, `access.too-much` when the role holds a
/// permission the person who makes it does not hold.
pub async fn create_role<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: CreateRole,
) -> Result<Authorized<RoleView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let access = ctx
        .require(&actor, Permission::ManageRoles, Place::Organization)
        .await?;
    let name = clean_name(&input.name)?;
    let permissions = set_of(&input.permissions);
    let role = ctx.new_role(name, input.two_step).await?;
    let event = ctx.event(
        by(actor.person.id),
        entity(RecordKind::Role, role.id),
        vec![
            set_to(member::role::NAME, json!(role.name)),
            set_to(member::role::PERMISSIONS, json!(keys(&permissions))),
            set_to(member::role::TWO_STEP, json!(role.two_step)),
        ],
    )?;
    let (stored, stored_permissions) = (
        role.clone(),
        permissions.iter().copied().collect::<Vec<_>>(),
    );
    let maker = actor.person.id;
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_policy(transaction).await?;
                // Nobody gives a role what they do not hold, as it is stored now.
                let held = held_in::<S>(transaction, maker, Place::Organization).await?;
                ensure_no_escalation(&held, &set_of(&stored_permissions)).map_err(S::refused)?;
                S::insert_role(transaction, &stored, &stored_permissions, &[], &[]).await
            })
        })
        .await
        .map_err(|error| {
            change_failed::<S>(
                &error,
                Stops::new(ErrorCode::NotFound, ErrorCode::NameTaken),
            )
        })?;
    ctx.note(
        SecurityAction::RoleCreated,
        Some(actor.person.id),
        Some(entity(RecordKind::Role, role.id)),
    )
    .await;
    Ok(access.authorize(view(&RoleRecord { role, permissions })))
}

/// Refuses, inside a change after the policy lock, permissions added to the role that `editor` does
/// not hold, judged on what they hold now; says what they hold in the organization and whether the
/// edit adds any (`None`: it leaves the permissions as they are). Taking a permission away needs
/// nothing.
async fn adds_in<S: AuthStore>(
    transaction: &mut S::Transaction,
    editor: UserId,
    current: &RoleRecord,
    wanted: Option<&BTreeSet<Permission>>,
) -> Result<(Evaluation, bool), S::Error> {
    let held = held_in::<S>(transaction, editor, Place::Organization).await?;
    let Some(wanted) = wanted else {
        return Ok((held, false));
    };
    let added: BTreeSet<Permission> = wanted.difference(&current.permissions).copied().collect();
    ensure_no_escalation(&held, &added).map_err(S::refused)?;
    Ok((held, !added.is_empty()))
}

/// Changes a role: its name, its permissions, its two-step switch.
///
/// # Errors
/// `access.forbidden` without *Manage roles*, `resource.not-found` for an unknown role,
/// `request.invalid` for a name that cannot be one, `name.taken`, `access.too-much` when a
/// permission is added that the person who asks does not hold, `access.would-lock-out` when it
/// would leave nobody who can manage roles.
pub async fn change_role<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ChangeRole,
) -> Result<Authorized<RoleView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let access = ctx
        .require(&actor, Permission::ManageRoles, Place::Organization)
        .await?;
    let before = ctx.role_or_missing(input.role).await?;
    let (record, editor, version) = (
        entity(RecordKind::Role, before.role.id),
        actor.person.id,
        input.version,
    );
    if before.role.version != version {
        return Err(AppError::stale(record, Place::Organization, editor));
    }
    let name = match &input.name {
        Some(name) => clean_name(name)?,
        None => before.role.name.clone(),
    };
    if is_new_or_changed(Some(&before.role.name), &name) {
        ctx.refuse_a_persons_handle(&name).await?;
    }
    let permissions = input
        .permissions
        .as_deref()
        .map_or_else(|| before.permissions.clone(), set_of);
    let two_step = input.two_step.unwrap_or(before.role.two_step);
    let id = before.role.id;
    let event = ctx.event(
        by(actor.person.id),
        entity(RecordKind::Role, id),
        vec![
            FieldChange {
                field: member::role::NAME.to_owned(),
                before: Some(json!(before.role.name)),
                after: Some(json!(name)),
            },
            FieldChange {
                field: member::role::PERMISSIONS.to_owned(),
                before: Some(json!(keys(&before.permissions))),
                after: Some(json!(keys(&permissions))),
            },
            FieldChange {
                field: member::role::TWO_STEP.to_owned(),
                before: Some(json!(before.role.two_step)),
                after: Some(json!(two_step)),
            },
            counted_up(before.role.version),
        ],
    )?;
    let (new_name, new_permissions) = (
        name.clone(),
        permissions.iter().copied().collect::<Vec<_>>(),
    );
    let wanted = input.permissions.as_deref().map(set_of);
    let why = Why::default();
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_policy(transaction).await?;
                // The role is read now, after the lock.
                let Some(current) = S::role_in(transaction, id).await? else {
                    return Err(stopped.stop::<S>(ErrorCode::NotFound));
                };
                if current.role.version != version {
                    return Err(stopped.stop::<S>(ErrorCode::VersionChanged));
                }
                let (_, adds) =
                    adds_in::<S>(transaction, editor, &current, wanted.as_ref()).await?;
                let state_before = S::organization_state_in(transaction).await?;
                if !S::update_role(transaction, id, &new_name, two_step, Version::new(version))
                    .await?
                {
                    return Err(stopped.stop::<S>(ErrorCode::VersionChanged));
                }
                S::replace_role_permissions(transaction, id, &new_permissions).await?;
                if adds {
                    ensure_may_give_its_agents_in::<S>(transaction, editor, id).await?;
                }
                let state_after = S::organization_state_in(transaction).await?;
                ensure_a_manager_remains(&state_before, &state_after).map_err(S::refused)
            })
        })
        .await
        .map_err(|error| {
            why.answer_with::<S>(&error, ErrorCode::NotFound, ErrorCode::NameTaken)
                .about(&record, Place::Organization, editor)
        })?;
    ctx.note(
        SecurityAction::RoleChanged,
        Some(actor.person.id),
        Some(entity(RecordKind::Role, id)),
    )
    .await;
    let mut role = before.role;
    role.name = name;
    role.two_step = two_step;
    role.version = next(role.version);
    Ok(access.authorize(view(&RoleRecord { role, permissions })))
}

/// Deletes a role, with the levels it set. A role that somebody has is deleted only with a
/// `replacement`: every row that gave it gives the replacement instead (nobody gives a role they
/// do not hold themselves).
///
/// # Errors
/// `access.forbidden` without *Manage roles*, `resource.not-found` for an unknown role,
/// `request.invalid` when the replacement is the role itself, `role.in-use` for a role that
/// somebody has, deleted without a replacement, `access.too-much` when the replacement holds more
/// than the person who asks holds where it would be given, `access.would-lock-out` when it would
/// leave nobody who can manage roles.
pub async fn delete_role<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DeleteRole,
) -> Result<Done, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    ctx.require(&actor, Permission::ManageRoles, Place::Organization)
        .await?;
    let id = ctx.role_or_missing(input.role).await?.role.id;
    let replacement = match input.replacement {
        Some(other) if other == id => return Err(ErrorCode::InvalidRequest.into()),
        Some(other) => Some(ctx.role_or_missing(other).await?.role.id),
        None => None,
    };
    let event = ctx.event(
        by(actor.person.id),
        entity(RecordKind::Role, id),
        vec![
            changed("role"),
            set_to(
                "replacement",
                json!(replacement.map(|replacement| replacement.to_string())),
            ),
        ],
    )?;
    let (giver, now, mut ids) = (actor.person.id, ctx.now(), ctx.owned_ids());
    let events = ctx.event_maker(by(giver));
    let made = ctx
        .store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_policy(transaction).await?;
                let before = S::organization_state_in(transaction).await?;
                let rows = S::assignments_of_role_in(transaction, id).await?;
                let mut made = Vec::new();
                // An agent of the organization holds its role like a person in a row; a stopped one
                // never works again and loses it. A working one holds the replacement afterwards,
                // in its groups too: only somebody who could give it that deletes the role.
                let agents = working_agents_with_role_in::<S>(transaction, id).await?;
                let takes_its_place = match (agents.is_empty(), replacement) {
                    (true, _) => None,
                    (false, None) => return Err(S::refused(Refusal::InUse)),
                    (false, Some(replacement)) => Some(replacement),
                };
                for (mut agent, places) in agents {
                    agent.role = takes_its_place;
                    ensure_may_give_agent_in::<S>(transaction, giver, (&agent, &places), None)
                        .await?;
                }
                take_role_from_agents_in::<S>(transaction, &events, (giver, id), takes_its_place)
                    .await?;
                if !rows.is_empty() {
                    // Judged on the rows that are stored now, after the lock.
                    let Some(replacement) = replacement else {
                        return Err(S::refused(Refusal::InUse));
                    };
                    made = replace::give_to_replacement::<S>(
                        transaction,
                        giver,
                        &rows,
                        replacement,
                        now,
                        &mut ids,
                    )
                    .await?;
                }
                if !S::delete_role(transaction, id).await? {
                    return Err(S::aborted());
                }
                let after = S::organization_state_in(transaction).await?;
                ensure_a_manager_remains(&before, &after).map_err(S::refused)?;
                Ok(made)
            })
        })
        .await
        .map_err(|error| change_failed::<S>(&error, Stops::both(ErrorCode::NotFound)))?;
    // Every row that the replacement made is a permission change of its own (ADR-0025, decision 9).
    for row in &made {
        ctx.note(
            SecurityAction::AssignmentCreated,
            Some(actor.person.id),
            Some(entity(RecordKind::Assignment, row.id)),
        )
        .await;
    }
    ctx.note(
        SecurityAction::RoleDeleted,
        Some(actor.person.id),
        Some(entity(RecordKind::Role, id)),
    )
    .await;
    Ok(Done)
}

/// The level of each field.
type FieldLevels = Vec<(FieldKey, FieldLevel)>;

/// The levels of a kind of people information, for each kind.
type PeopleLevels = Vec<(PeopleKind, PeopleLevel)>;

/// The levels of a starting role: for each field, and for each kind of people information.
fn starting_levels(starting: StartingRole) -> (FieldLevels, PeopleLevels) {
    let fields = Field::ALL
        .iter()
        .map(|field| ((*field).into(), starting.field_level(*field)))
        .collect();
    let people = PeopleKind::ALL
        .iter()
        .map(|kind| (*kind, starting.people_level(*kind)))
        .collect();
    (fields, people)
}

/// Gives a starting role back the permissions and levels it had at the start (*Reset to the
/// starting permissions*). The name stays; so do the levels set for single projects.
///
/// # Errors
/// `access.forbidden` without *Manage roles*, `resource.not-found` for an unknown role,
/// `request.invalid` for a role that is not a copy of a starting role, `access.too-much` when
/// the reset adds a permission or a level the person who asks does not hold themselves,
/// `access.would-lock-out` when it would leave nobody who can manage roles.
pub async fn reset_role<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ResetRole,
) -> Result<Authorized<RoleView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let access = ctx
        .require(&actor, Permission::ManageRoles, Place::Organization)
        .await?;
    let before = ctx.role_or_missing(input.role).await?;
    let starting = before
        .role
        .starting
        .as_ref()
        .map(TechnicalName::as_str)
        .and_then(StartingRole::from_code)
        .ok_or(ErrorCode::InvalidRequest)?;
    let (record, editor, version) = (
        entity(RecordKind::Role, before.role.id),
        actor.person.id,
        input.version,
    );
    if before.role.version != version {
        return Err(AppError::stale(record, Place::Organization, editor));
    }
    let permissions: BTreeSet<Permission> = starting.permissions().into_iter().collect();
    let (fields, people) = starting_levels(starting);
    let id = before.role.id;
    let event = ctx.event(
        by(actor.person.id),
        entity(RecordKind::Role, id),
        vec![
            FieldChange {
                field: member::role::PERMISSIONS.to_owned(),
                before: Some(json!(keys(&before.permissions))),
                after: Some(json!(keys(&permissions))),
            },
            counted_up(before.role.version),
        ],
    )?;
    let (name, new_permissions, wanted) = (
        before.role.name.clone(),
        permissions.iter().copied().collect::<Vec<_>>(),
        permissions.clone(),
    );
    let why = Why::default();
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_policy(transaction).await?;
                // The reset adds what the role lacks now and sets levels: nobody gives what they
                // do not hold, judged on the role and on the person as they are stored now.
                let Some(current) = S::role_in(transaction, id).await? else {
                    return Err(stopped.stop::<S>(ErrorCode::NotFound));
                };
                if current.role.version != version {
                    return Err(stopped.stop::<S>(ErrorCode::VersionChanged));
                }
                let (held, adds) =
                    adds_in::<S>(transaction, editor, &current, Some(&wanted)).await?;
                if fields
                    .iter()
                    .any(|(field, level)| held.field_level(*field) < *level)
                    || people
                        .iter()
                        .any(|(kind, level)| held.kind_level(*kind) < *level)
                {
                    return Err(S::refused(Refusal::TooMuch));
                }
                let state_before = S::organization_state_in(transaction).await?;
                let levels_before = levels::levels_in::<S>(transaction, id, None).await?;
                let version = Version::new(version);
                if !S::update_role(transaction, id, &name, starting.two_step(), version).await? {
                    return Err(stopped.stop::<S>(ErrorCode::VersionChanged));
                }
                S::replace_role_permissions(transaction, id, &new_permissions).await?;
                S::replace_role_levels(transaction, id, &fields, &people).await?;
                let levels_after = levels::levels_in::<S>(transaction, id, None).await?;
                if adds || levels::sees_more(&levels_before, &levels_after, id) {
                    ensure_may_give_its_agents_in::<S>(transaction, editor, id).await?;
                }
                let state_after = S::organization_state_in(transaction).await?;
                ensure_a_manager_remains(&state_before, &state_after).map_err(S::refused)
            })
        })
        .await
        .map_err(|error| {
            why.answer::<S>(&error, ErrorCode::NotFound)
                .about(&record, Place::Organization, editor)
        })?;
    ctx.note(
        SecurityAction::RoleReset,
        Some(actor.person.id),
        Some(entity(RecordKind::Role, id)),
    )
    .await;
    let mut role = before.role;
    role.two_step = starting.two_step();
    role.version = next(role.version);
    Ok(access.authorize(view(&RoleRecord { role, permissions })))
}

/// The roles, in the order of roles, a page at a time. In *Organization settings* (`place` is
/// `None`) it takes *Manage roles*; on a project it takes *Decide who has which role* there,
/// because that is where a person chooses a role to give.
///
/// # Errors
/// `access.forbidden` without the permission, `resource.not-found` for a project the person may
/// not know about, `request.invalid` for a cursor that is not one.
pub async fn roles<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: RolesQuery,
) -> Result<Authorized<RoleList>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let access = match input.place {
        None => {
            ctx.require(&actor, Permission::ManageRoles, Place::Organization)
                .await?
        }
        Some(project) => {
            ctx.require(&actor, Permission::DecideRoles, Place::Project(project))
                .await?
        }
    };
    let mut records = ctx
        .store()
        .roles()
        .await
        .map_err(|error| internal::<S>(&error))?;
    if input.giveable {
        records.retain(|record| ensure_no_escalation(&access, &record.permissions).is_ok());
    }
    let page = bb_core::paging::window(records.len(), input.cursor.as_deref(), input.limit)
        .ok_or(ErrorCode::InvalidRequest)?;
    Ok(access.authorize(RoleList {
        roles: records[page.start..page.end].iter().map(view).collect(),
        next_cursor: page.next,
    }))
}
