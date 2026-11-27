//! The starting roles are made once, at the first start (SEC-08, ADR-0025 decisions 4 and 5).
//!
//! A system use case makes editable copies of the six roles from the one definition in
//! `bb-policy`, with an event and a security-log entry (never in a migration); after that the
//! definition is read only by *Reset to the starting permissions*. The same use case gives every
//! person who was an administrator in M1 the Administrator role for the whole organization, one
//! change, one event and one log entry each. A starting role that came later (*HR*, ADR-0025,
//! amendment M6) is made once on a server whose roles were made before it, when its migration left
//! a row that says so, and a permission that came later (*Create agents that work for you*,
//! *Manage releases*, *Share dashboards*) is given to the copies of the starting roles that hold it
//! at the start, the same way (below). It runs at every start and does only what is still to do,
//! so it can be stopped half way and run again.

use bb_core::access::{AppliesTo, Assignment, Role};
use bb_core::event::{Actor, FieldChange, RecordKind};
use bb_core::id::{AssignmentId, RoleId};
use bb_core::message::Message;
use bb_core::sign_in::SecurityAction;
use bb_core::technical::TechnicalName;
use bb_core::version::FIRST_VERSION;
use bb_policy::{Permission, StartingRole};
use serde_json::json;

use crate::auth::{
    AppError, AuthStore, Ctx, Stops, change_failed, changed, entity, fixed_entity, internal, set_to,
};
use crate::member;

/// Makes the starting roles if they were not made yet, and gives the people who were
/// administrators in M1 their role. There is nothing to say: it only does what is left.
pub struct CreateStartingRoles;

/// The role of a starting role, ready to be stored: the role, with the levels it starts with.
pub(crate) struct NewRole {
    pub(crate) role: Role,
    pub(crate) permissions: Vec<Permission>,
    pub(crate) fields: Vec<(bb_core::fields::FieldKey, bb_core::access::FieldLevel)>,
    pub(crate) people: Vec<(
        bb_core::people_kinds::PeopleKind,
        bb_core::access::PeopleLevel,
    )>,
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The copy of a starting role as it is made at the start.
    pub(crate) fn new_starting_role(&self, starting: StartingRole) -> Result<NewRole, AppError> {
        let key = TechnicalName::new(starting.code())
            .map_err(|error| AppError::Internal(error.to_string()))?;
        let id = RoleId::generate(&mut self.ids())
            .map_err(|error| AppError::Internal(error.to_string()))?;
        Ok(NewRole {
            role: Role {
                id,
                name: Message::from(starting.name()).render(),
                starting: Some(key),
                position: i64::try_from(starting.index()).unwrap_or(i64::MAX),
                two_step: starting.two_step(),
                version: FIRST_VERSION,
            },
            permissions: starting.permissions(),
            fields: bb_core::fields::Field::ALL
                .iter()
                .map(|field| ((*field).into(), starting.field_level(*field)))
                .collect(),
            people: bb_core::people_kinds::PeopleKind::ALL
                .iter()
                .map(|kind| (*kind, starting.people_level(*kind)))
                .collect(),
        })
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The row that gives `person` the Administrator role for the whole organization, after the
    /// starting roles were made (once): what setup stores together with the first account
    /// (ADR-0025, decision 5).
    pub(crate) async fn administrator_assignment(
        &self,
        person: bb_core::id::UserId,
    ) -> Result<Assignment, AppError> {
        create_starting_roles(self, CreateStartingRoles).await?;
        let administrator = role_of(self, StartingRole::Administrator).await?;
        Ok(Assignment {
            id: AssignmentId::generate(&mut self.ids())
                .map_err(|error| AppError::Internal(error.to_string()))?,
            person: Some(person),
            group: None,
            role: Some(administrator),
            project: None,
            applies_to: AppliesTo::Organization,
            given_at: self.now(),
        })
    }
}

/// Makes the starting roles once and gives the M1 administrators the Administrator role.
///
/// # Errors
/// Fails when the store fails.
pub async fn create_starting_roles<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    _input: CreateStartingRoles,
) -> Result<(), AppError> {
    let store = ctx.store();
    let made = store
        .starting_roles_made()
        .await
        .map_err(|error| internal::<S>(&error))?;
    if !made {
        let roles = StartingRole::ALL
            .iter()
            .map(|starting| ctx.new_starting_role(*starting))
            .collect::<Result<Vec<_>, _>>()?;
        let names: Vec<serde_json::Value> = roles.iter().map(|new| json!(new.role.name)).collect();
        let event = ctx.event(
            Actor::System,
            fixed_entity(RecordKind::StartingRoles, "made")?,
            vec![set_to("roles", serde_json::Value::Array(names))],
        )?;
        let now = ctx.now();
        let made_now = store
            .record_change(&event, move |transaction| {
                Box::pin(async move {
                    S::lock_policy(transaction).await?;
                    // Two servers that start together both saw "not made" above; the one that
                    // gets the lock second finds them made and stops, which is not a failure.
                    if S::starting_roles_made_in(transaction).await? {
                        return Err(S::aborted());
                    }
                    for new in &roles {
                        S::insert_role(
                            transaction,
                            &new.role,
                            &new.permissions,
                            &new.fields,
                            &new.people,
                        )
                        .await?;
                    }
                    S::mark_starting_roles_made(transaction, now).await?;
                    Ok(true)
                })
            })
            .await;
        match made_now {
            Ok(_) => {
                ctx.note(
                    SecurityAction::StartingRolesCreated,
                    None,
                    Some(fixed_entity(RecordKind::StartingRoles, "made")?),
                )
                .await;
            }
            Err(error) if S::is_aborted(&error) => {}
            Err(error) => return Err(change_failed::<S>(&error, Stops::NONE)),
        }
    }
    create_the_roles_that_are_due(ctx).await?;
    give_the_permissions_that_are_due(ctx).await?;
    give_the_old_administrators_their_role(ctx).await
}

/// Makes the starting roles that came after the others were made, once each: a role that has
/// the mark of its starting role already is not made again, and the row that said it was due goes
/// in the same change.
async fn create_the_roles_that_are_due<S: AuthStore>(ctx: &Ctx<'_, S>) -> Result<(), AppError> {
    let due = ctx
        .store()
        .starting_roles_due()
        .await
        .map_err(|error| internal::<S>(&error))?;
    for key in due {
        let Some(starting) = StartingRole::from_code(key.as_str()) else {
            continue;
        };
        let new = ctx.new_starting_role(starting)?;
        let id = new.role.id;
        let maker = ctx.event_maker(Actor::System);
        // The event is made inside the change, and only when the role is made there: whether it
        // is there already is judged after the lock, on what is stored.
        let made = ctx
            .store()
            .record_changes(&[], move |transaction| {
                Box::pin(async move {
                    S::lock_policy(transaction).await?;
                    // Another server that started at the same time may have made it already.
                    let due_now = S::starting_roles_due_in(transaction).await?;
                    if !due_now.contains(&key) {
                        return Ok(false);
                    }
                    let there = S::starting_role_there_in(transaction, key.clone()).await?;
                    if !there {
                        S::insert_role(
                            transaction,
                            &new.role,
                            &new.permissions,
                            &new.fields,
                            &new.people,
                        )
                        .await?;
                        let event = maker
                            .create(
                                entity(RecordKind::Role, id),
                                vec![set_to(member::role::NAME, json!(new.role.name))],
                            )
                            .map_err(|_| S::aborted())?;
                        S::append_follow_up_event(transaction, &event).await?;
                    }
                    S::clear_starting_role_due(transaction, &key).await?;
                    Ok(!there)
                })
            })
            .await
            .map_err(|error| change_failed::<S>(&error, Stops::NONE))?;
        if made {
            ctx.note(
                SecurityAction::RoleCreated,
                None,
                Some(entity(RecordKind::Role, id)),
            )
            .await;
        }
    }
    Ok(())
}

/// The ID of the role that is the copy of the starting role `starting`, made again from the
/// definition when nobody has it any more (only possible where nobody could use the roles yet).
async fn role_of<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    starting: StartingRole,
) -> Result<RoleId, AppError> {
    let roles = ctx
        .store()
        .roles()
        .await
        .map_err(|error| internal::<S>(&error))?;
    if let Some(found) = roles.iter().find(|record| {
        record.role.starting.as_ref().map(TechnicalName::as_str) == Some(starting.code())
    }) {
        return Ok(found.role.id);
    }
    let new = ctx.new_starting_role(starting)?;
    let id = new.role.id;
    let event = ctx.event(
        Actor::System,
        entity(RecordKind::Role, id),
        vec![changed("role")],
    )?;
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_policy(transaction).await?;
                S::insert_role(
                    transaction,
                    &new.role,
                    &new.permissions,
                    &new.fields,
                    &new.people,
                )
                .await
            })
        })
        .await
        .map_err(|error| change_failed::<S>(&error, Stops::NONE))?;
    ctx.note(
        SecurityAction::RoleCreated,
        None,
        Some(entity(RecordKind::Role, id)),
    )
    .await;
    Ok(id)
}

/// Gives each person of the list of M1 administrators the Administrator role for the whole
/// organization, and takes them off the list in the same change.
async fn give_the_old_administrators_their_role<S: AuthStore>(
    ctx: &Ctx<'_, S>,
) -> Result<(), AppError> {
    let waiting = ctx
        .store()
        .legacy_administrators()
        .await
        .map_err(|error| internal::<S>(&error))?;
    if waiting.is_empty() {
        return Ok(());
    }
    let administrator = role_of(ctx, StartingRole::Administrator).await?;
    for person in waiting {
        let assignment = Assignment {
            id: AssignmentId::generate(&mut ctx.ids())
                .map_err(|error| AppError::Internal(error.to_string()))?,
            person: Some(person),
            group: None,
            role: Some(administrator),
            project: None,
            applies_to: AppliesTo::Organization,
            given_at: ctx.now(),
        };
        let id = assignment.id;
        let event = ctx.event(
            Actor::System,
            entity(RecordKind::Assignment, id),
            vec![
                set_to("role", json!(administrator.to_string())),
                set_to("applies_to", json!(AppliesTo::Organization.code())),
            ],
        )?;
        ctx.store()
            .record_change(&event, move |transaction| {
                Box::pin(async move {
                    S::lock_policy(transaction).await?;
                    // Another server that started at the same time may have given it already.
                    let has_it = S::assignments_on_in(transaction, None)
                        .await?
                        .iter()
                        .any(|row| row.person == Some(person) && row.role == Some(administrator));
                    if !has_it {
                        S::insert_assignment(transaction, &assignment).await?;
                    }
                    S::delete_legacy_administrator(transaction, person).await
                })
            })
            .await
            .map_err(|error| change_failed::<S>(&error, Stops::NONE))?;
        ctx.note(
            SecurityAction::AssignmentCreated,
            None,
            Some(entity(RecordKind::Assignment, id)),
        )
        .await;
    }
    Ok(())
}

/// The permission keys of a role, in the order of the catalogue.
fn keys(permissions: &[Permission]) -> Vec<&'static str> {
    permissions
        .iter()
        .map(|permission| permission.code())
        .collect()
}

/// The copies of the starting roles that hold `permission` at the start, by ID.
fn holders(roles: &[crate::access::RoleRecord], permission: Permission) -> Vec<RoleId> {
    roles
        .iter()
        .filter(|record| {
            record
                .role
                .starting
                .as_ref()
                .and_then(|key| StartingRole::from_code(key.as_str()))
                .is_some_and(|starting| starting.permissions().contains(&permission))
        })
        .map(|record| record.role.id)
        .collect()
}

/// Gives each permission that is due to the copies of the starting roles whose definition holds it,
/// once, and takes the row that said it was due away in the same change.
///
/// # Errors
/// Fails when the store fails.
async fn give_the_permissions_that_are_due<S: AuthStore>(ctx: &Ctx<'_, S>) -> Result<(), AppError> {
    let due = ctx
        .store()
        .starting_permissions_due()
        .await
        .map_err(|error| internal::<S>(&error))?;
    for key in due {
        let roles = ctx
            .store()
            .roles()
            .await
            .map_err(|error| internal::<S>(&error))?;
        let candidates = match Permission::from_code(key.as_str()) {
            Some(permission) => holders(&roles, permission),
            None => Vec::new(),
        };
        let maker = ctx.event_maker(Actor::System);
        // One change: the permission to each copy that lacks it, an event for each, and the row
        // taken away. Judged after the lock, on what is stored: another server that started at
        // the same moment may have given it already.
        let given = ctx
            .store()
            .record_changes(&[], move |transaction| {
                Box::pin(async move {
                    S::lock_policy(transaction).await?;
                    if !S::starting_permissions_due_in(transaction)
                        .await?
                        .contains(&key)
                    {
                        return Ok(Vec::new());
                    }
                    let mut given = Vec::new();
                    if let Some(permission) = Permission::from_code(key.as_str()) {
                        for id in candidates {
                            let Some(record) = S::role_in(transaction, id).await? else {
                                continue;
                            };
                            if record.permissions.contains(&permission) {
                                continue;
                            }
                            let before: Vec<Permission> =
                                record.permissions.iter().copied().collect();
                            let mut after = before.clone();
                            after.push(permission);
                            after.sort();
                            S::replace_role_permissions(transaction, id, &after).await?;
                            let event = maker
                                .create(
                                    entity(RecordKind::Role, id),
                                    vec![FieldChange {
                                        field: member::role::PERMISSIONS.to_owned(),
                                        before: Some(json!(keys(&before))),
                                        after: Some(json!(keys(&after))),
                                    }],
                                )
                                .map_err(|_| S::aborted())?;
                            S::append_follow_up_event(transaction, &event).await?;
                            given.push(id);
                        }
                    }
                    S::clear_starting_permission_due(transaction, &key).await?;
                    Ok(given)
                })
            })
            .await
            .map_err(|error| change_failed::<S>(&error, Stops::NONE))?;
        for role in given {
            ctx.note(
                SecurityAction::RoleChanged,
                None,
                Some(entity(RecordKind::Role, role)),
            )
            .await;
        }
    }
    Ok(())
}
