//! The records past their keep period that only an administrator deletes (ADR-0045, decision 6;
//! ADR-0035, decision 7): the rows of the group *by an administrator* of `KEEP_KINDS`, today work
//! days, time entries and the documents of a project (ADR-0045, amendment 2026-12-04), whose period
//! is the project's, so they are counted and deleted one project at a time. One use case counts, for each person and in total, what of a kind is past
//! its period, when the page asks (no job counts or deletes them), and one deletes it on *Delete
//! them*, for everybody or for one person. Both need *Change organization settings*, which no access
//! key holds and no agent acts with. A deletion takes along everything that tells about the records
//! (the store's part), and is written to the security log with whose records and how many: an event
//! about each person holds the count.

use std::sync::Arc;

use bb_core::ErrorCode;
use bb_core::agent::AgentOwner;
use bb_core::document_restriction::DocumentSight;
use bb_core::event::RecordKind;
use bb_core::id::UserId;
use bb_core::keeping::{KeepGroup, KeepKind, KeepRule, Length, Step, rule};
use bb_core::people_kinds::PeopleKind;
use bb_core::settings::Layers;
use bb_core::sign_in::SecurityAction;
use bb_core::time::day::date_of;
use bb_core::wording::Region;
use bb_policy::{Authorized, Evaluation, Masked, PeopleContext, Permission, PersonRef, Place};
use jiff::Timestamp;
use jiff::civil::Date;
use serde_json::json;

use crate::access::Actor;
use crate::auth::{
    AppError, AuthStore, Ctx, SecurityEvent, Stops, by, change_failed, entity, internal, set_to,
};
use crate::documents::Reached;
use crate::keeping::KEEP_STEP_ROWS;
use crate::member;
use crate::ports::ChangeStore;
use crate::store_macros::{reads, writes};

/// The most people a count of old records names: the answer says when more have old records.
pub const OLD_PEOPLE_MAX: usize = 500;

/// How many records of one kind of one person are past the keep period.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OldCount {
    /// The person.
    pub person: UserId,
    /// How many of their records.
    pub count: u64,
}

/// What the records past their keep period need from storage. The store knows, for each kind of
/// the group *by an administrator*, which rows and which date, and what goes with a record.
pub trait OldRecordStore: ChangeStore + 'static {
    reads! {
        /// How many records of `kind` each person has with a date before `before`, by person; a
        /// person without such records is left out. Counted when asked: no job counts them.
        fn old_records(kind: KeepKind, before: Date) -> Vec<OldCount>;
        /// How many records of `kind`, a kind of the group *by itself*, its job would delete with
        /// the cutoff `before`: the rows its purge chooses, without a limit. Counted when an
        /// administrator asks what a changed period would delete; no job counts.
        fn count_past(kind: KeepKind, before: Timestamp) -> u64;
        /// Deletes for good at most `limit` saved searches, dashboards and releases that went into
        /// the trash before `before`, each with its parts and the events about it, and says how
        /// many went; a release that an issue names stays (ADR-0045, amendment 2026-11-24). The
        /// issues and their files have purges of their own.
        fn purge_trashed_records(before: Timestamp, limit: u64) -> u64;
    }

    writes! {
        /// One step of *Delete them*: deletes at most `limit` records of `kind` with a date before
        /// `before`, of one person or of everybody, with everything that tells about them (their
        /// parts, the events of their changes, the notifications about them); how many of whose
        /// were deleted, counted from the deleted records.
        fn delete_old_records(
            kind: KeepKind,
            before: Date,
            person: Option<UserId>,
            limit: u64
        ) -> Vec<OldCount>;
    }
}

/// How many records of a kind are past the keep period, for each person and in total.
pub struct OldRecordsQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The kind of records: one of the group *by an administrator*.
    pub kind: KeepKind,
    /// The project, by its ID or short name: needed for documents, whose period is the project's,
    /// and refused for any other kind.
    pub project: Option<String>,
}

/// *Delete them*: the records of a kind past the keep period, of everybody or of one person.
pub struct DeleteOldRecords {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The kind of records: one of the group *by an administrator*.
    pub kind: KeepKind,
    /// One person; `None` for everybody.
    pub person: Option<UserId>,
    /// The date the administrator's count gave (`OldRecords::before`, as `2026-11-18`): the records
    /// before it are deleted, and only while it is still the date of the period now.
    pub before: String,
    /// The project, by its ID or short name: needed for documents, and refused for any other kind.
    pub project: Option<String>,
}

/// The records of one person that are past the keep period.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldOfPerson {
    /// The person, as the reader sees people in the settings of the organization.
    pub person: PersonRef,
    /// The ID of the person, for *Delete them* of one person; none when the reader does not see
    /// the person by name.
    pub id: Option<UserId>,
    /// How many of their records.
    pub count: u64,
}

/// The records of a kind past the keep period.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldRecords {
    /// The kind of records.
    pub kind: KeepKind,
    /// The keep period in force.
    pub length: Length,
    /// The records with a date before this one are past it.
    pub before: Date,
    /// How many there are.
    pub total: u64,
    /// How many of each person, in the order of their names, at most [`OLD_PEOPLE_MAX`].
    pub people: Vec<OldOfPerson>,
    /// Whether more people have old records than the list names.
    pub truncated: bool,
}

impl Masked for OldRecords {}

/// How many records were deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeletedRecords {
    /// The count.
    pub deleted: u64,
}

impl Masked for DeletedRecords {}

/// What a deletion of a kind writes: the members of the event about each person (how many went,
/// and before which date) and the action of the security log. Only the kinds of the group *by an
/// administrator* have them.
struct Written {
    deleted: &'static str,
    before: &'static str,
    action: SecurityAction,
}

/// The row of `kind`, when an administrator deletes it; any other kind is not found here.
fn deleted_by_an_administrator(kind: KeepKind) -> Result<(&'static KeepRule, Written), AppError> {
    let written = match kind {
        KeepKind::WorkDays => Written {
            deleted: member::work_day::DELETED,
            before: member::work_day::BEFORE,
            action: SecurityAction::WorkDaysDeleted,
        },
        KeepKind::TimeEntries => Written {
            deleted: member::time_entry::OLD_DELETED,
            before: member::time_entry::OLD_BEFORE,
            action: SecurityAction::TimeEntriesDeleted,
        },
        KeepKind::Documents => Written {
            deleted: member::old_documents::DELETED,
            before: member::old_documents::BEFORE,
            action: SecurityAction::DocumentsDeleted,
        },
        KeepKind::IpAddresses
        | KeepKind::Sessions
        | KeepKind::SignUpLinks
        | KeepKind::EmailChangeLinks
        | KeepKind::AgentRequests
        | KeepKind::Drafts
        | KeepKind::Notifications
        | KeepKind::Trash
        | KeepKind::DocumentTrash
        | KeepKind::Uploads
        | KeepKind::DeadJobs
        | KeepKind::AppGrants
        | KeepKind::ToolCalls
        | KeepKind::AwayTimes
        | KeepKind::SecurityLog
        | KeepKind::Backups
        | KeepKind::DataExports => return Err(ErrorCode::NotFound.into()),
    };
    let row = rule(kind);
    debug_assert_eq!(row.group, KeepGroup::ByAnAdministrator);
    Ok((row, written))
}

/// Where the records of a count or of *Delete them* are past their period: before a date, or, for
/// the documents of one project, with a newest version before the start of that date.
#[derive(Clone)]
enum Past {
    /// Work days and time entries, by their day.
    Day(Date),
    /// The documents of the project that the administrator sees (the one rule of sight of
    /// documents, ADR-0051, decision 7), by the moment their newest version was saved.
    Documents(DocumentSight, Timestamp),
}

/// What is past the period of the place with the first date still inside it, `before`: the day
/// itself, or for documents the moment that day starts (`Ctx::documents_kept_from`, the one cutoff
/// of documents); none for documents kept for *none*, of which nothing is offered to *Delete them*.
fn past_of(place: &OldPlace, before: Date, documents: Option<Timestamp>) -> Option<Past> {
    match (&place.sight, documents) {
        (None, _) => Some(Past::Day(before)),
        (Some(sight), Some(start)) => Some(Past::Documents(sight.clone(), start)),
        (Some(_), None) => None,
    }
}

/// The settings a kind's period is read with and the place it counts in: the organization's, or
/// for documents the project's, as far as the administrator sees its documents (refused without
/// one, and a project for any other kind).
struct OldPlace {
    layers: Layers,
    sight: Option<DocumentSight>,
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The place of a count or of *Delete them* of `kind` by `actor`: for documents only what
    /// they see of the project's documents, by the one rule of sight (ADR-0051, decision 7).
    ///
    /// # Errors
    /// For documents as for `Ctx::documents_of`; `request.invalid` without a project for documents
    /// or with one for any other kind.
    async fn old_place(
        &self,
        actor: &Actor,
        kind: KeepKind,
        project: Option<&str>,
    ) -> Result<OldPlace, AppError> {
        match (rule(kind).by_project(), project) {
            (true, Some(project)) => {
                let Reached { project, seen } = self.documents_of(actor, project, None).await?;
                Ok(OldPlace {
                    layers: self.project_layers(project.id).await?,
                    sight: Some(seen.sight),
                })
            }
            (true, None) | (false, Some(_)) => Err(ErrorCode::InvalidRequest.into()),
            (false, None) => Ok(OldPlace {
                layers: self.setting_layers_of(None).await?,
                sight: None,
            }),
        }
    }

    /// The actor, when they may delete records past their keep period.
    pub(super) async fn keeper(
        &self,
        session_token: &str,
    ) -> Result<(Actor, Arc<Evaluation>), AppError> {
        let actor = self.actor(session_token).await?;
        let evaluation = self
            .require(
                &actor,
                Permission::ChangeOrganizationSettings,
                Place::Organization,
            )
            .await?;
        Ok((actor, evaluation))
    }

    /// The first date still inside the period of `row` today with the settings `layers`, also as
    /// they would be after a change: the one date of the count, of *Delete them* and of the count
    /// of what a changed period would leave past it.
    pub(crate) fn kept_from_today_with(
        &self,
        row: &KeepRule,
        layers: &Layers,
    ) -> Result<Date, AppError> {
        let today = date_of(self.now(), Region::of(layers).zone());
        row.kept_from(layers, today)
            .ok_or(AppError::Refused(ErrorCode::InvalidRequest))
    }
}

/// How many records of a kind of the group *by an administrator* are past the keep period, for
/// each person and in total.
///
/// # Errors
/// `access.forbidden` without *Change organization settings*, `resource.not-found` for a kind that
/// Bugaboo deletes by itself; for documents, as for the documents of the project the person names:
/// they count only what the person sees of them.
pub async fn old_records<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: OldRecordsQuery,
) -> Result<Authorized<OldRecords>, AppError> {
    let (actor, evaluation) = ctx.keeper(&input.session_token).await?;
    let (row, _) = deleted_by_an_administrator(input.kind)?;
    let place = ctx
        .old_place(&actor, input.kind, input.project.as_deref())
        .await?;
    let before = ctx.kept_from_today_with(row, &place.layers)?;
    let length = row.length(&place.layers);
    let failed = |error| internal::<S>(&error);
    let documents = ctx
        .documents_kept_from(&place.layers)?
        .map(|(_, start)| start);
    let counts = match past_of(&place, before, documents) {
        Some(Past::Day(before)) => ctx
            .store()
            .old_records(input.kind, before)
            .await
            .map_err(failed)?,
        Some(Past::Documents(sight, before)) => ctx
            .store()
            .old_documents(&sight, before)
            .await
            .map_err(failed)?,
        None => Vec::new(),
    };
    let ids: Vec<_> = counts.iter().map(|old| old.person).collect();
    ctx.preload_people(&ids).await?;
    let mut people = Vec::with_capacity(counts.len());
    for OldCount { person, count } in &counts {
        let shown = ctx
            .person_ref(
                &evaluation,
                people_kind_of(input.kind),
                PeopleContext::Management,
                *person,
            )
            .await?;
        let id = matches!(shown, PersonRef::Name { .. }).then_some(*person);
        people.push(OldOfPerson {
            person: shown,
            id,
            count: *count,
        });
    }
    // In the order of their names; people not shown by name after them.
    people.sort_by_key(|old| name_of(&old.person));
    let truncated = people.len() > OLD_PEOPLE_MAX;
    people.truncate(OLD_PEOPLE_MAX);
    Ok(evaluation.authorize(OldRecords {
        kind: input.kind,
        length,
        before,
        total: counts.iter().map(|old| old.count).sum(),
        people,
        truncated,
    }))
}

/// Who the people of a count of `kind` are, as the reader may see them: the people of work days and
/// time entries, or the makers of documents.
const fn people_kind_of(kind: KeepKind) -> PeopleKind {
    match kind {
        KeepKind::Documents => PeopleKind::Authors,
        _ => PeopleKind::TimeEntries,
    }
}

/// The name a person is sorted by: none sorts last.
fn name_of(person: &PersonRef) -> (bool, String) {
    match person {
        PersonRef::Name { name, .. } => (false, name.to_lowercase()),
        _ => (true, String::new()),
    }
}

/// Clears the legal-hold name of a removed person whose last kept work day is gone, in the change
/// that deleted it: the name is kept for the work days and no longer (ADR-0044, decision 6). No job
/// and no other route clears it.
async fn clear_hold_after_last_day<S: AuthStore>(
    transaction: &mut S::Transaction,
    person: UserId,
) -> Result<(), S::Error> {
    if S::work_day_before_in(transaction, person, Date::MAX)
        .await?
        .is_none()
    {
        S::clear_legal_hold(transaction, person).await?;
    }
    Ok(())
}

/// Refuses the account of an agent of the organization as the person whose records go: it is no
/// person, so it is not there.
fn no_agent_account(person: Option<UserId>) -> Result<(), AppError> {
    if person.is_some_and(AgentOwner::acts_for_the_organization) {
        return Err(ErrorCode::NotFound.into());
    }
    Ok(())
}

/// *Delete them*: deletes the records of a kind of the group *by an administrator* that are past
/// the keep period, of everybody or of one person, with everything that tells about them, and
/// writes each person's deletion to the security log.
///
/// # Errors
/// `access.forbidden` without *Change organization settings*, `resource.not-found` for a kind that
/// Bugaboo deletes by itself or for the account of an agent of the organization, which is no
/// person, `request.invalid` for a `before` that is no date,
/// `keeping.past-changed` when it is not the date of the period now: the period changed, or a day
/// passed, since the count; for documents, as for the documents of the project the person names:
/// only what the person sees of them is deleted.
pub async fn delete_old_records<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DeleteOldRecords,
) -> Result<Authorized<DeletedRecords>, AppError> {
    let (actor, evaluation) = ctx.keeper(&input.session_token).await?;
    no_agent_account(input.person)?;
    let (row, written) = deleted_by_an_administrator(input.kind)?;
    let asked: Date = input
        .before
        .parse()
        .map_err(|_| AppError::Refused(ErrorCode::InvalidRequest))?;
    let place = ctx
        .old_place(&actor, input.kind, input.project.as_deref())
        .await?;
    let before = ctx.kept_from_today_with(row, &place.layers)?;
    if before != asked {
        return Err(ErrorCode::KeepPastChanged.into());
    }
    let documents = ctx
        .documents_kept_from(&place.layers)?
        .map(|(_, start)| start);
    let Some(past) = past_of(&place, before, documents) else {
        return Ok(evaluation.authorize(DeletedRecords { deleted: 0 }));
    };
    // In steps of the one shape of deleting (ADR-0045, decision 5), each a short change with its
    // events and its entries of the security log, until a step deletes less than it may; the
    // counts come from the deleted records. A request that stops between steps leaves every step
    // it committed written down; asking again with the same date deletes the rest.
    let mut deleted = 0;
    let (kind, person) = (input.kind, input.person);
    let (deleted_member, before_member) = (written.deleted, written.before);
    let note = ctx.security_event(written.action, Some(actor.person.id), None);
    loop {
        let maker = ctx.event_maker(by(actor.person.id));
        let (note, past) = (note.clone(), past.clone());
        let (step, notes) = ctx
            .store()
            .record_changes(&[], move |transaction| {
                Box::pin(async move {
                    let step = match &past {
                        Past::Day(before) => {
                            S::delete_old_records(
                                transaction,
                                kind,
                                *before,
                                person,
                                KEEP_STEP_ROWS,
                            )
                            .await?
                        }
                        Past::Documents(sight, before) => {
                            S::delete_old_documents(
                                transaction,
                                sight,
                                *before,
                                person,
                                KEEP_STEP_ROWS,
                            )
                            .await?
                        }
                    };
                    if kind == KeepKind::WorkDays {
                        for old in &step {
                            clear_hold_after_last_day::<S>(transaction, old.person).await?;
                        }
                    }
                    let mut notes = Vec::with_capacity(step.len());
                    for old in &step {
                        let about = entity(RecordKind::Person, old.person);
                        let mut members = vec![
                            set_to(deleted_member, json!(old.count)),
                            set_to(before_member, json!(before.to_string())),
                        ];
                        if let Past::Documents(sight, _) = &past {
                            members.push(set_to(
                                member::old_documents::PROJECT,
                                json!(sight.project.to_string()),
                            ));
                        }
                        let event = maker
                            .create(about.clone(), members)
                            .map_err(|_| S::aborted())?;
                        S::append_follow_up_event(transaction, &event).await?;
                        let entry = SecurityEvent {
                            subject: Some(about),
                            ..note.clone()
                        };
                        S::append_security_log_in_change(transaction, &entry).await?;
                        notes.push(entry);
                    }
                    Ok((step, notes))
                })
            })
            .await
            .map_err(|error| change_failed::<S>(&error, Stops::NONE))?;
        for entry in &notes {
            ctx.log_written(entry, Ok(()));
        }
        let rows = step.iter().map(|old| old.count).sum();
        deleted += rows;
        if !Step::of(rows, KEEP_STEP_ROWS).more {
            break;
        }
    }
    Ok(evaluation.authorize(DeletedRecords { deleted }))
}
