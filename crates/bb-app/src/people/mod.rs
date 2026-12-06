//! Groups (SEC-02): making, renaming and deleting groups, and who is in them. People and their
//! accounts are in `auth`; roles and who has which role are in `roles`.
//!
//! Every change asks the engine first (*Manage groups* for the whole organization), refuses what
//! would leave nobody who can manage roles, writes its domain event and a security-log entry, and
//! returns data only as `Authorized<T>`. Putting a person into a group gives them the group's
//! roles, so it is held to the same rule as giving a role: nobody puts somebody into a group that
//! holds more than they hold themselves (ADR-0025, decision 6).

mod corrections;
mod group_page;
mod list;
mod standing;
mod switch_off;
mod used_by;

pub(crate) use corrections::ChangedBy;
pub use corrections::{
    AskEmailChange, ChangeMyName, ConfirmEmailChange, CorrectEmail, CorrectName, CorrectionStore,
    MyName, ask_e_mail_change, change_my_name, confirm_e_mail_change, correct_e_mail, correct_name,
};
pub use group_page::{GROUP_ROLES_MAX, GroupQuery, group};
pub(crate) use list::write_cursor;
pub use list::{
    AssignmentChoicesQuery, ChoiceKind, ChoicePage, ChoiceView, HeldRole, MemberChoicesQuery,
    PeopleQuery, PersonDetail, PersonLine, PersonPage, PersonQuery, member_choices, people, person,
};
pub use standing::StandingStore;
pub(crate) use switch_off::state_change;
pub use switch_off::{SwitchOff, SwitchOn, SwitchedOff, switch_off, switch_off_in, switch_on};
pub use used_by::{GroupDetail, GroupUsedBy, RoleUsedBy};

use bb_core::ErrorCode;
use bb_core::access::{Group, GroupMember};
use bb_core::event::RecordKind;
use bb_core::id::{GroupId, ProjectId, UserId};
use bb_core::names::is_new_or_changed;
use bb_core::people_kinds::PeopleKind;
use bb_core::sign_in::SecurityAction;
use bb_core::version::Version;
use bb_core::version::{FIRST_VERSION, counted_up, next};
use bb_policy::guards::ensure_a_manager_remains;
use bb_policy::{Authorized, Masked, PeopleContext, Permission, PersonRef, Place};
use jiff::Timestamp;
use serde::Serialize;
use serde_json::json;

use crate::access::{ensure_may_give_in, ensure_may_lift_in};
use crate::auth::{
    AppError, AuthStore, Ctx, Done, Stops, by, change_failed, changed, entity, internal,
};
use crate::input::clean_name;
use crate::member;
use crate::projects::Why;

/// Make a group.
pub struct CreateGroup {
    /// The secret of the session of the request.
    pub session_token: String,
    /// What the group is called.
    pub name: String,
}

/// Rename a group.
pub struct RenameGroup {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The group.
    pub group: GroupId,
    /// The version the person looked at; a change made meanwhile stops this one.
    pub version: i64,
    /// The new name.
    pub name: String,
}

/// Delete a group, with its members and the rows that give it a role.
pub struct DeleteGroup {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The group.
    pub group: GroupId,
}

/// Put a person into a group.
pub struct AddGroupMember {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The group.
    pub group: GroupId,
    /// The person.
    pub person: UserId,
}

/// Take a person out of a group.
pub struct RemoveGroupMember {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The group.
    pub group: GroupId,
    /// The person.
    pub person: UserId,
}

/// List the groups, in *Organization settings* or for choosing one on a project.
pub struct GroupsQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project the person chooses a group for, or `None` for *Organization settings*.
    pub place: Option<ProjectId>,
    /// Where the page starts: the `next_cursor` of the page before.
    pub cursor: Option<String>,
    /// How many groups the page holds at most.
    pub limit: u32,
}

/// List the people in a group.
pub struct GroupMembersQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The group.
    pub group: GroupId,
    /// Where the page starts: the `next_cursor` of the page before.
    pub cursor: Option<String>,
    /// How many people the page holds at most.
    pub limit: u32,
}

/// A group as it is shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GroupView {
    /// The ID of the group.
    pub id: GroupId,
    /// What it is called.
    pub name: String,
    /// Counts up with every change; a change is made on the version that was looked at.
    pub version: i64,
}

impl Masked for GroupView {}

impl From<&Group> for GroupView {
    fn from(group: &Group) -> Self {
        Self {
            id: group.id,
            name: group.name.clone(),
            version: group.version,
        }
    }
}

/// The groups, by name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GroupList {
    /// The groups on this page.
    pub groups: Vec<GroupView>,
    /// Where the next page starts; `None` on the last page.
    pub next_cursor: Option<String>,
}

impl Masked for GroupList {}

/// One person in a group, shown as the viewer may see them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MemberView {
    /// The person.
    pub person: PersonRef,
    /// When they were put into the group.
    pub added_at: Timestamp,
}

/// A group with the people in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GroupMembers {
    /// The group.
    pub group: GroupView,
    /// The people on this page, in the order they were put there.
    pub members: Vec<MemberView>,
    /// Where the next page starts; `None` on the last page.
    pub next_cursor: Option<String>,
}

impl Masked for GroupMembers {}

impl<S: AuthStore> Ctx<'_, S> {
    /// The group, or `resource.not-found`.
    async fn group_or_missing(&self, id: GroupId) -> Result<Group, AppError> {
        self.store()
            .group(id)
            .await
            .map_err(|error| internal::<S>(&error))?
            .ok_or(AppError::Refused(ErrorCode::NotFound))
    }

    /// The group as a name in a sentence, or `resource.not-found` for a group that is gone (a row
    /// that names a group the store does not have was read between two changes).
    pub(crate) async fn group_view(&self, id: GroupId) -> Result<GroupView, AppError> {
        Ok(GroupView::from(&self.group_or_missing(id).await?))
    }
}

/// Creates a group.
///
/// # Errors
/// `access.forbidden` without *Manage groups*, `request.invalid` for a name that cannot be one,
/// `name.taken` when another group has the name or a person has or had it as a handle.
pub async fn create_group<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: CreateGroup,
) -> Result<Authorized<GroupView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let access = ctx
        .require(&actor, Permission::ManageGroups, Place::Organization)
        .await?;
    let name = clean_name(&input.name)?;
    ctx.refuse_a_persons_handle(&name).await?;
    let group = Group {
        id: GroupId::generate(&mut ctx.ids())
            .map_err(|error| AppError::Internal(error.to_string()))?,
        name,
        version: FIRST_VERSION,
    };
    let event = ctx.event(
        by(actor.person.id),
        entity(RecordKind::Group, group.id),
        crate::event_members::group_created(&group),
    )?;
    let stored = group.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move { S::insert_group(transaction, &stored).await })
        })
        .await
        .map_err(|error| change_failed::<S>(&error, Stops::both(ErrorCode::NameTaken)))?;
    ctx.note(
        SecurityAction::GroupCreated,
        Some(actor.person.id),
        Some(entity(RecordKind::Group, group.id)),
    )
    .await;
    Ok(access.authorize(GroupView::from(&group)))
}

/// Renames a group.
///
/// # Errors
/// `access.forbidden` without *Manage groups*, `resource.not-found` for an unknown group,
/// `request.invalid` for a name that cannot be one, `name.taken` when another group has it,
/// `edit.version-changed` when somebody changed the group since it was looked at.
pub async fn rename_group<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: RenameGroup,
) -> Result<Authorized<GroupView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let access = ctx
        .require(&actor, Permission::ManageGroups, Place::Organization)
        .await?;
    let name = clean_name(&input.name)?;
    let before = ctx.group_or_missing(input.group).await?;
    if is_new_or_changed(Some(&before.name), &name) {
        ctx.refuse_a_persons_handle(&name).await?;
    }
    let id = before.id;
    let (record, editor) = (entity(RecordKind::Group, id), actor.person.id);
    if before.version != input.version {
        return Err(AppError::stale(record, Place::Organization, editor));
    }
    let event = ctx.event(
        by(actor.person.id),
        entity(RecordKind::Group, id),
        vec![
            bb_core::event::FieldChange {
                field: member::group::NAME.to_owned(),
                before: Some(json!(before.name)),
                after: Some(json!(name)),
            },
            counted_up(before.version),
        ],
    )?;
    let (new_name, version) = (name.clone(), input.version);
    let why = Why::default();
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                // A group that is gone, or one somebody changed since the person looked.
                if S::rename_group(transaction, id, &new_name, Version::new(version)).await? {
                    Ok(())
                } else {
                    Err(stopped.stop::<S>(ErrorCode::VersionChanged))
                }
            })
        })
        .await
        .map_err(|error| {
            why.answer::<S>(&error, ErrorCode::NameTaken).about(
                &record,
                Place::Organization,
                editor,
            )
        })?;
    ctx.note(
        SecurityAction::GroupRenamed,
        Some(actor.person.id),
        Some(entity(RecordKind::Group, id)),
    )
    .await;
    Ok(access.authorize(GroupView {
        id,
        name,
        version: next(before.version),
    }))
}

/// Deletes a group, with its members and the rows that give it a role.
///
/// # Errors
/// `access.forbidden` without *Manage groups*, `resource.not-found` for an unknown group,
/// `access.would-lock-out` when it would leave nobody who can manage roles,
/// `group.restricts-documents` while it restricts a folder or a document.
pub async fn delete_group<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DeleteGroup,
) -> Result<Done, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    ctx.require(&actor, Permission::ManageGroups, Place::Organization)
        .await?;
    let id = ctx.group_or_missing(input.group).await?.id;
    let event = ctx.event(
        by(actor.person.id),
        entity(RecordKind::Group, id),
        vec![changed("group")],
    )?;
    let by_person = actor.person.id;
    // The saved searches and the dashboards that stop being shared with the group have an event
    // each.
    let mut events = vec![event];
    events.extend(ctx.events_of_a_deleted_group(by_person, id).await?);
    events.extend(
        ctx.dashboard_events_of_a_deleted_group(by_person, id)
            .await?,
    );
    let why = Why::default();
    let stopped = why.clone();
    ctx.store()
        .record_changes(&events, move |transaction| {
            Box::pin(async move {
                S::lock_policy(transaction).await?;
                // Deleting the group lifts the *No access* it has, for its people.
                ensure_may_lift_in::<S>(transaction, by_person, id).await?;
                // A group that restricts a folder or a document stays: without it, they would be
                // open to the whole project (ADR-0051, decision 6).
                if S::group_restricts_documents(transaction, id).await? {
                    return Err(stopped.stop::<S>(ErrorCode::GroupRestrictsDocuments));
                }
                let before = S::organization_state_in(transaction).await?;
                if !S::delete_group(transaction, id).await? {
                    return Err(S::aborted());
                }
                // A saved search or a dashboard is no longer shared with a group that is gone.
                S::delete_shares_with_group(transaction, id).await?;
                S::delete_dashboard_shares_with_group(transaction, id).await?;
                let after = S::organization_state_in(transaction).await?;
                ensure_a_manager_remains(&before, &after).map_err(S::refused)
            })
        })
        .await
        .map_err(|error| why.answer::<S>(&error, ErrorCode::NotFound))?;
    ctx.note(
        SecurityAction::GroupDeleted,
        Some(actor.person.id),
        Some(entity(RecordKind::Group, id)),
    )
    .await;
    Ok(Done)
}

/// Puts a person into a group.
///
/// # Errors
/// `access.forbidden` without *Manage groups*, `resource.not-found` for an unknown group or
/// person, `access.too-much` when the group holds a role with more than the person who asks holds
/// where the role is given.
pub async fn add_group_member<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: AddGroupMember,
) -> Result<Done, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    ctx.require(&actor, Permission::ManageGroups, Place::Organization)
        .await?;
    let group = ctx.group_or_missing(input.group).await?;
    if ctx
        .store()
        .person(input.person)
        .await
        .map_err(|error| internal::<S>(&error))?
        .is_none()
    {
        return Err(ErrorCode::NotFound.into());
    }
    let member = GroupMember {
        group: group.id,
        person: input.person,
        added_at: ctx.now(),
    };
    let event = ctx.event(
        by(actor.person.id),
        entity(RecordKind::Group, group.id),
        crate::event_members::group_member_added(),
    )?;
    let giver = actor.person.id;
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_policy(transaction).await?;
                // The person gets every role of the group: the person who asks must hold all of
                // it, at every place the group has it, as it is stored now.
                for row in S::assignments_of_group_in(transaction, member.group).await? {
                    ensure_may_give_in::<S>(transaction, giver, &row).await?;
                }
                S::insert_group_member(transaction, &member).await
            })
        })
        .await
        .map_err(|error| {
            change_failed::<S>(
                &error,
                Stops::new(ErrorCode::NotFound, ErrorCode::InvalidRequest),
            )
        })?;
    ctx.note(
        SecurityAction::GroupMemberAdded,
        Some(actor.person.id),
        Some(entity(RecordKind::Group, group.id)),
    )
    .await;
    Ok(Done)
}

/// Takes a person out of a group.
///
/// # Errors
/// `access.forbidden` without *Manage groups*, `resource.not-found` for an unknown group or a
/// person who is not in it, `access.would-lock-out` when it would leave nobody who can manage
/// roles.
pub async fn remove_group_member<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: RemoveGroupMember,
) -> Result<Done, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    ctx.require(&actor, Permission::ManageGroups, Place::Organization)
        .await?;
    let group = ctx.group_or_missing(input.group).await?.id;
    let person = input.person;
    let event = ctx.event(
        by(actor.person.id),
        entity(RecordKind::Group, group),
        vec![changed("member")],
    )?;
    let by_person = actor.person.id;
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_policy(transaction).await?;
                // Taking the person out lifts the *No access* the group has, for them.
                ensure_may_lift_in::<S>(transaction, by_person, group).await?;
                let before = S::organization_state_in(transaction).await?;
                if !S::delete_group_member(transaction, group, person).await? {
                    return Err(S::aborted());
                }
                let after = S::organization_state_in(transaction).await?;
                ensure_a_manager_remains(&before, &after).map_err(S::refused)
            })
        })
        .await
        .map_err(|error| change_failed::<S>(&error, Stops::both(ErrorCode::NotFound)))?;
    ctx.note(
        SecurityAction::GroupMemberRemoved,
        Some(actor.person.id),
        Some(entity(RecordKind::Group, group)),
    )
    .await;
    Ok(Done)
}

/// The groups, by name, a page at a time.
///
/// In *Organization settings* the list takes *Manage groups*; on a project it takes *Decide who has
/// which role* there, because that is where a person chooses a group to give a role to.
///
/// # Errors
/// `access.forbidden` without the permission, `resource.not-found` for a project the person may
/// not know about, `request.invalid` for a cursor that is not one.
pub async fn groups<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: GroupsQuery,
) -> Result<Authorized<GroupList>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let access = match input.place {
        None => {
            ctx.require(&actor, Permission::ManageGroups, Place::Organization)
                .await?
        }
        Some(project) => {
            ctx.require(&actor, Permission::DecideRoles, Place::Project(project))
                .await?
        }
    };
    let groups = ctx
        .store()
        .groups()
        .await
        .map_err(|error| internal::<S>(&error))?;
    let page = bb_core::paging::window(groups.len(), input.cursor.as_deref(), input.limit)
        .ok_or(ErrorCode::InvalidRequest)?;
    Ok(access.authorize(GroupList {
        groups: groups[page.start..page.end]
            .iter()
            .map(GroupView::from)
            .collect(),
        next_cursor: page.next,
    }))
}

/// The people in a group, a page at a time, each shown as the viewer may see them: people who
/// manage groups see names (M2-Q3).
///
/// # Errors
/// `access.forbidden` without *Manage groups*, `resource.not-found` for an unknown group,
/// `request.invalid` for a cursor that is not one.
pub async fn group_members<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: GroupMembersQuery,
) -> Result<Authorized<GroupMembers>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let access = ctx
        .require(&actor, Permission::ManageGroups, Place::Organization)
        .await?;
    let group = ctx.group_or_missing(input.group).await?;
    let rows = ctx
        .store()
        .group_members(group.id)
        .await
        .map_err(|error| internal::<S>(&error))?;
    let page = bb_core::paging::window(rows.len(), input.cursor.as_deref(), input.limit)
        .ok_or(ErrorCode::InvalidRequest)?;
    let mut members = Vec::with_capacity(page.end - page.start);
    for row in &rows[page.start..page.end] {
        members.push(MemberView {
            person: ctx
                .person_ref(
                    &access,
                    PeopleKind::ProjectMembers,
                    PeopleContext::Management,
                    row.person,
                )
                .await?,
            added_at: row.added_at,
        });
    }
    Ok(access.authorize(GroupMembers {
        group: GroupView::from(&group),
        members,
        next_cursor: page.next,
    }))
}
