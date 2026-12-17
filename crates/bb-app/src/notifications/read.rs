//! Reading the notifications of a person and marking them as read (NTF-01, SEC-06, ADR-0033 §2,
//! §4).
//!
//! The row was checked when it was built; it is checked again here, every time it is shown: a
//! person who lost access to the issue since gets nothing of it (the row is left out whole, and
//! is not counted), the fields are read with the mask the person has now, and the people are
//! shown as the kinds of people information say for this person now.

use std::collections::{HashMap, HashSet};

use bb_core::ErrorCode;
use bb_core::comment::Comment;
use bb_core::document::Document;
use bb_core::document::links::DocumentNews;
use bb_core::event::{FieldChange, RecordKind};
use bb_core::files::Attachment;
use bb_core::history::FileEvent;
use bb_core::id::{
    AttachmentId, CommentId, DocumentId, EntityId, IssueId, NotificationId, ProjectId, UserId,
};
use bb_core::issue::Issue;
use bb_core::many_changes::ManyChangeStatus;
use bb_core::notification::{
    AT_ONCE_MAX, MailBatch, Notification, NotificationFilter, NotificationKind,
};
use bb_core::paging::{Cut, LOOKED_AT_MAX, page_len, read_len};
use bb_core::people_kinds::PeopleKind;
use bb_policy::{Authorized, Evaluation, PeopleContext, PersonRef, Place};
use serde_json::json;

use super::plan::{edit_note_of, file_lock_note_of, renewal_failed, run_status_of};
use super::types::{
    NotificationItem, NotificationPage, NotificationWhat, NotificationsQuery, ReadNotifications,
    Unread, UnreadQuery, Which,
};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, Done, Stops, by, change_failed, entity, internal};
use crate::documents::member as document_member;
use crate::event_members::text_set;
use crate::files::is_listed;
use crate::files::member as file_member;
use crate::history::ChangeReader;
use crate::member::notifications as member;
use crate::relations::LineMaker;

/// The comment a row is about, if it is about one.
fn comment_of(row: &Notification) -> Option<CommentId> {
    row.record
        .filter(|_| file_of(row).is_none() && document_id_of(row).is_none())
        .and_then(|record| CommentId::from_bytes(record.to_bytes()).ok())
}

/// The file a row is about, if it is about one: the build marked it with the member `file`.
fn file_of(row: &Notification) -> Option<AttachmentId> {
    row.changes
        .iter()
        .any(|change| change.field == file_member::FILE)
        .then_some(row.record)
        .flatten()
        .and_then(|record| AttachmentId::from_bytes(record.to_bytes()).ok())
}

/// The document a row is about, with what happened to it, if it is about one: the build made it
/// with the document and marked it with the member `document-news`.
fn document_of(row: &Notification) -> Option<(DocumentId, DocumentNews)> {
    let id = row.document?;
    let news = row
        .changes
        .iter()
        .find(|change| change.field == document_member::NEWS)?
        .after
        .as_ref()?
        .as_str()
        .and_then(DocumentNews::from_code)?;
    Some((id, news))
}

/// The document a row is about, if it is about one: news of a document, or the lock of a file
/// (the build made both with the document).
fn document_id_of(row: &Notification) -> Option<DocumentId> {
    row.changes
        .iter()
        .any(|change| {
            change.field == document_member::NEWS || change.field == document_member::FILE_LOCK_NOTE
        })
        .then_some(row.document)
        .flatten()
}

/// The batch of e-mail a row belongs to: its issue, its document, or the rest.
pub(super) const fn batch_of(row: &Notification) -> MailBatch {
    MailBatch::of(row.issue, row.document)
}

/// What a page of notifications is shaped with: the person, the issue lines and the people shown
/// so far, which are looked up once for the page.
pub(super) struct Reading<'a> {
    actor: &'a Actor,
    maker: LineMaker,
    changes: ChangeReader,
    /// The people shown so far, by the kind they were shown as.
    people: HashMap<UserId, PersonRef>,
    /// The issues and comments the rows of a batch name, read in one statement each (PERF-05).
    issues: HashMap<IssueId, Issue>,
    comments: HashMap<CommentId, Comment>,
    /// The files the rows of a batch name.
    files: HashMap<AttachmentId, Attachment>,
    /// The documents the rows of a batch name, each with its line (none when its project is gone).
    documents: HashMap<DocumentId, (Document, Option<crate::documents::DocumentLine>)>,
    /// Everything that was looked for, found or not: an issue or a comment that is gone (purged) is
    /// not looked for again by every row that names it.
    looked_for: HashSet<EntityId>,
}

impl<S: AuthStore> Ctx<'_, S> {
    /// What shapes notifications for `actor`: the issue types, the fields and the people are read
    /// once for all of them.
    pub(super) async fn reading_for<'a>(&self, actor: &'a Actor) -> Result<Reading<'a>, AppError> {
        Ok(Reading {
            actor,
            maker: self.line_maker().await?,
            changes: self.change_reader().await?,
            people: HashMap::new(),
            issues: HashMap::new(),
            comments: HashMap::new(),
            files: HashMap::new(),
            documents: HashMap::new(),
            looked_for: HashSet::new(),
        })
    }

    /// Reads the issues and the comments that these rows name, one statement for each kind, so a
    /// page costs the same however many rows it has. A row that names something not read here is
    /// read on its own by `notification_item`.
    pub(super) async fn read_what_rows_name(
        &self,
        reading: &mut Reading<'_>,
        rows: &[Notification],
    ) -> Result<(), AppError> {
        let mut issues: Vec<IssueId> = rows
            .iter()
            .filter_map(|row| row.issue)
            .filter(|id| !reading.looked_for.contains(&EntityId::from(*id)))
            .collect();
        issues.sort();
        issues.dedup();
        let mut comments: Vec<CommentId> = rows
            .iter()
            .filter_map(comment_of)
            .filter(|id| !reading.looked_for.contains(&EntityId::from(*id)))
            .collect();
        comments.sort();
        comments.dedup();
        let mut files: Vec<AttachmentId> = rows
            .iter()
            .filter_map(file_of)
            .filter(|id| !reading.looked_for.contains(&EntityId::from(*id)))
            .collect();
        files.sort();
        files.dedup();
        let mut documents: Vec<DocumentId> = rows
            .iter()
            .filter_map(document_id_of)
            .filter(|id| !reading.looked_for.contains(&EntityId::from(*id)))
            .collect();
        documents.sort();
        documents.dedup();
        reading
            .looked_for
            .extend(documents.iter().copied().map(EntityId::from));
        if !documents.is_empty() {
            let found = self
                .store()
                .documents_by_ids(documents)
                .await
                .map_err(|error| internal::<S>(&error))?;
            // The lines of all of them, from one read of the projects (PERF-N1).
            let lines = self.document_lines(&found).await?;
            for (document, line) in found.into_iter().zip(lines) {
                reading.documents.insert(document.id, (document, line));
            }
        }
        reading
            .looked_for
            .extend(files.iter().copied().map(EntityId::from));
        reading
            .looked_for
            .extend(issues.iter().copied().map(EntityId::from));
        reading
            .looked_for
            .extend(comments.iter().copied().map(EntityId::from));
        if !issues.is_empty() {
            for issue in self.issues_named(&issues).await? {
                reading.issues.insert(issue.id, issue);
            }
        }
        if !files.is_empty() {
            for file in self
                .store()
                .attachments_by_ids(&files)
                .await
                .map_err(|error| internal::<S>(&error))?
            {
                reading.files.insert(file.id, file);
            }
        }
        if !comments.is_empty() {
            // The marks of all their texts at once, so a page costs one read (PERF-N1).
            self.load_comment_marks(&comments).await?;
            for comment in self
                .store()
                .comments_by_ids(&comments)
                .await
                .map_err(|error| internal::<S>(&error))?
            {
                reading.comments.insert(comment.id, comment);
            }
        }
        // The rights in every project the rows name, from one read and not one for each project.
        let projects: Vec<_> = rows
            .iter()
            .filter_map(|row| row.issue)
            .filter_map(|id| reading.issues.get(&id))
            .map(|issue| issue.project)
            .collect();
        // The projects the rights were read with are known to the lines: one read for both. The
        // lines get them only when the rights were batched (two or more projects not kept yet);
        // otherwise a line decides on its own for the project it names, which is the same
        // decision. The kept rights live for one request, so neither can go stale.
        if let Some(read) = self
            .evaluate_projects(reading.actor.person.id, &projects)
            .await?
        {
            reading.maker.know_projects(&projects, &read);
        }
        Ok(())
    }

    /// One notification as the person reads it now; `None` when there is nothing in it for them
    /// any more: they may not see the issue, the comment is gone, or every field is hidden.
    pub(super) async fn notification_item(
        &self,
        reading: &mut Reading<'_>,
        row: &Notification,
    ) -> Result<Option<NotificationItem>, AppError> {
        let actor = reading.actor;
        // What a batch did not read first is read for this row alone.
        self.read_what_rows_name(reading, std::slice::from_ref(row))
            .await?;
        let (issue_line, held) = if let Some(id) = row.issue {
            let Some(issue) = reading.issues.get(&id).cloned() else {
                return Ok(None);
            };
            let Some(line) = self.line_of(actor, &mut reading.maker, &issue).await? else {
                return Ok(None);
            };
            let held = self
                .evaluation_of(actor, Place::Project(issue.project))
                .await?;
            (Some((line, issue)), held)
        } else {
            // A row about a document is judged in its project, as one about an issue: the author
            // is shown as the reader sees people there.
            let place = document_of(row)
                .and_then(|(id, _)| reading.documents.get(&id))
                .map_or(Place::Organization, |(document, _)| {
                    Place::Project(document.project)
                });
            (None, self.evaluation_of(actor, place).await?)
        };
        let Some(what) = self
            .notification_what(reading, &held, issue_line.as_ref(), row)
            .await?
        else {
            return Ok(None);
        };
        let by = match (row.by, row.kind) {
            // Whoever changed the person's own work day is named to them (ADR-0035, decision 7).
            (
                Some(person),
                NotificationKind::WorkDayChanged | NotificationKind::WorkTimesChanged,
            ) => Some(
                self.person_ref(
                    &held,
                    PeopleKind::Authors,
                    PeopleContext::OwnWorkDay,
                    person,
                )
                .await?,
            ),
            (Some(person), _) => Some(self.notification_person(reading, &held, person).await?),
            (None, _) => None,
        };
        Ok(Some(NotificationItem {
            id: row.id,
            kind: row.kind,
            at: row.at,
            read: row.read_at.is_some(),
            comment: comment_of(row).filter(|_| matches!(what, NotificationWhat::Comment { .. })),
            issue: issue_line.map(|(line, _)| line),
            by,
            what,
        }))
    }

    /// Who did it, as the kind *Authors* says for the reader.
    async fn notification_person(
        &self,
        reading: &mut Reading<'_>,
        held: &Evaluation,
        person: UserId,
    ) -> Result<PersonRef, AppError> {
        if let Some(known) = reading.people.get(&person) {
            return Ok(known.clone());
        }
        let shown = self
            .person_ref(held, PeopleKind::Authors, PeopleContext::Ordinary, person)
            .await?;
        reading.people.insert(person, shown.clone());
        Ok(shown)
    }

    /// What a row about a document says: the document as it is now, only when the person may
    /// still see it (the one rule of sight of documents); one in the trash is no news.
    async fn document_what(
        &self,
        reading: &Reading<'_>,
        id: DocumentId,
        news: DocumentNews,
    ) -> Result<Option<NotificationWhat>, AppError> {
        Ok(self
            .document_seen_now(reading, id)
            .await?
            .map(|document| NotificationWhat::Document { document, news }))
    }

    /// What a row about the lock of a file says: what happened to the lock, and the file as it
    /// is now, read as every row about a document is.
    async fn file_lock_what(
        &self,
        reading: &Reading<'_>,
        row: &Notification,
    ) -> Result<Option<NotificationWhat>, AppError> {
        let (Some((note, _)), Some(id)) = (file_lock_note_of(&row.changes), document_id_of(row))
        else {
            return Ok(None);
        };
        Ok(self
            .document_seen_now(reading, id)
            .await?
            .map(|document| NotificationWhat::FileLock { note, document }))
    }

    /// The line of a document a row names, as it is now: only when the person may still see it
    /// (the one rule of sight of documents) and it is not in the trash. Every row about a document
    /// is read through it.
    async fn document_seen_now(
        &self,
        reading: &Reading<'_>,
        id: DocumentId,
    ) -> Result<Option<crate::documents::DocumentLine>, AppError> {
        let Some((document, line)) = reading
            .documents
            .get(&id)
            .filter(|(document, _)| document.deleted_at.is_none())
            .cloned()
        else {
            return Ok(None);
        };
        if !self
            .person_sees_document(reading.actor.person.id, &document)
            .await?
        {
            return Ok(None);
        }
        Ok(line)
    }

    /// What the row says, read now.
    async fn notification_what(
        &self,
        reading: &mut Reading<'_>,
        held: &Evaluation,
        issue: Option<&(crate::relations::IssueLine, Issue)>,
        row: &Notification,
    ) -> Result<Option<NotificationWhat>, AppError> {
        let actor = reading.actor;
        if let Some((id, news)) = document_of(row) {
            return self.document_what(reading, id, news).await;
        }
        match row.kind {
            NotificationKind::EditNotice => {
                Ok(
                    edit_note_of(&row.changes).map(|note| NotificationWhat::EditNotice {
                        notice: note.notice,
                        part: note.part,
                    }),
                )
            }
            NotificationKind::RunEnded if renewal_failed(&row.changes) => {
                let Some(project) = row
                    .record
                    .and_then(|record| ProjectId::from_bytes(record.to_bytes()).ok())
                else {
                    return Ok(None);
                };
                Ok(Some(NotificationWhat::IssueIdsFailed {
                    project: self.project_label(actor, project).await?,
                }))
            }
            // The kind says it all; the row names the issue the timer runs on.
            NotificationKind::LongTimer
            | NotificationKind::AgentAsks
            | NotificationKind::PlanWaits
            | NotificationKind::ReadyForReview
            | NotificationKind::AgentGaveUp
            | NotificationKind::TimeFactorChanged => Ok(issue.map(|_| NotificationWhat::Plain)),
            // About an agent, a rule or the file of the person's data, not about an issue: the kind
            // says it all.
            NotificationKind::RuleRunsOutSoon
            | NotificationKind::AgentStopped
            | NotificationKind::AgentKeyRunsOutSoon
            | NotificationKind::OrganizationAgentPaused
            | NotificationKind::AgentsAskedFor
            | NotificationKind::SignInCapped
            | NotificationKind::VirusFound
            | NotificationKind::FileHeldBack
            | NotificationKind::FilesWaitForCheck
            | NotificationKind::ExportReady => Ok(Some(NotificationWhat::Plain)),
            NotificationKind::FileLock => self.file_lock_what(reading, row).await,
            NotificationKind::ExportByAdministrator | NotificationKind::DetailsCorrected => {
                Ok(Some(NotificationWhat::ByAdministrator {
                    reason: text_set(&row.changes, crate::member::REASON).map(str::to_owned),
                }))
            }
            NotificationKind::WorkDayChanged => Ok(work_day_change_of(&row.changes)),
            NotificationKind::WorkTimesChanged => Ok(work_times_change_of(&row.changes)),
            NotificationKind::RunEnded => Ok(row.record.map(|run| NotificationWhat::RunEnded {
                run,
                // Only a run that says it is done ended well: one that failed, one that was
                // stopped and work that gave up are not.
                done: run_status_of(&row.changes) == Some(ManyChangeStatus::Done),
            })),
            NotificationKind::Mentioned
            | NotificationKind::Assigned
            | NotificationKind::FollowedActivity
            | NotificationKind::FollowedFields => {
                let Some((_, issue)) = issue else {
                    return Ok(None);
                };
                if let Some(file) = file_of(row) {
                    // Whoever sees the issue sees its files (the file is read as `visible_attachment`
                    // reads it); a file that is gone or in the trash is no news. The name is the one
                    // the file has now.
                    let Some(found) = reading
                        .files
                        .get(&file)
                        .filter(|found| is_listed(found, false))
                    else {
                        return Ok(None);
                    };
                    return Ok(Some(NotificationWhat::File {
                        event: FileEvent::Added,
                        name: Some(found.name.clone()),
                    }));
                }
                if let Some(comment) = comment_of(row) {
                    let found = reading
                        .comments
                        .get(&comment)
                        .filter(|found| found.deleted_at.is_none());
                    let Some(found) = found else {
                        return Ok(None);
                    };
                    let view = self.comment_view(actor, held, issue, found).await?;
                    return Ok(Some(NotificationWhat::Comment { comment: view }));
                }
                // The fields as the person may see them now: what they lost sight of is left out.
                let fields = self
                    .changes_as_read(&mut reading.changes, actor, held, issue, &row.changes)
                    .await?;
                if fields.is_empty() {
                    // An assignment is still news without the fields; a change of fields that the
                    // person cannot see any more is not.
                    return Ok(
                        (row.kind == NotificationKind::Assigned).then_some(NotificationWhat::Plain)
                    );
                }
                Ok(Some(NotificationWhat::Changes { fields }))
            }
        }
    }

    /// How many unread notifications the person has that they may still see, at most
    /// `AT_ONCE_MAX`: no total ever counts what the person cannot see (ARCH-NO-COUNTERS).
    async fn count_unread(&self, reading: &mut Reading<'_>) -> Result<usize, AppError> {
        let rows = self
            .store()
            .notifications_of(
                reading.actor.person.id,
                NotificationFilter::Unread,
                None,
                u64::try_from(AT_ONCE_MAX).unwrap_or(u64::MAX),
            )
            .await
            .map_err(|error| internal::<S>(&error))?;
        self.read_what_rows_name(reading, &rows).await?;
        let mut count = 0;
        for row in &rows {
            if self.notification_item(reading, row).await?.is_some() {
                count += 1;
            }
        }
        Ok(count)
    }
}

/// The notifications of the person, newest first, a page at a time. The reader is caught up with
/// the events first, so the list is never behind what just happened.
///
/// # Errors
/// `request.invalid` for a cursor that is not one.
pub async fn notifications<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: NotificationsQuery,
) -> Result<Authorized<NotificationPage>, AppError> {
    let actor = ctx.inbox_owner(&input.session_token).await?;
    ctx.catch_up_notifications().await?;
    let held = ctx.evaluation_of(&actor, Place::Organization).await?;
    let mut before = match input.cursor.as_deref() {
        Some(text) => Some(
            text.parse::<NotificationId>()
                .map_err(|_| AppError::Refused(ErrorCode::InvalidRequest))?,
        ),
        None => None,
    };
    let len = page_len(Some(input.limit));
    let mut reading = ctx.reading_for(&actor).await?;
    let mut items: Vec<NotificationItem> = Vec::new();
    let mut more = false;
    // Rows the person may not see any more are skipped, so more rows are read until the page is
    // full, there are no more, or the request has looked at as many as one may (then the page is
    // shorter and the next one goes on from the last row looked at).
    let mut looked_at = 0_usize;
    let mut resume = None;
    'pages: loop {
        let rows = ctx
            .store()
            .notifications_of(actor.person.id, input.filter, before, read_len(len))
            .await
            .map_err(|error| internal::<S>(&error))?;
        let exhausted = rows.len() < usize::try_from(read_len(len)).unwrap_or(usize::MAX);
        ctx.read_what_rows_name(&mut reading, &rows).await?;
        for row in &rows {
            if looked_at == LOOKED_AT_MAX {
                more = true;
                resume = before;
                break 'pages;
            }
            looked_at += 1;
            if let Some(item) = ctx.notification_item(&mut reading, row).await? {
                if items.len() == len {
                    more = true;
                    break 'pages;
                }
                items.push(item);
            }
            before = Some(row.id);
        }
        if exhausted {
            break;
        }
    }
    let cut = Cut { items, more };
    let next_cursor = match resume {
        Some(last) => Some(last.to_string()),
        None => cut.next_cursor(|item| item.id.to_string()),
    };
    Ok(held.authorize(NotificationPage {
        items: cut.items,
        next_cursor,
    }))
}

/// How many unread notifications the person has that they may still see, at most
/// `AT_ONCE_MAX`.
///
/// # Errors
/// None besides a failing store.
pub async fn unread_notifications<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: UnreadQuery,
) -> Result<Authorized<Unread>, AppError> {
    let actor = ctx.inbox_owner(&input.session_token).await?;
    ctx.catch_up_notifications().await?;
    let held = ctx.evaluation_of(&actor, Place::Organization).await?;
    let mut reading = ctx.reading_for(&actor).await?;
    let unread = ctx.count_unread(&mut reading).await?;
    Ok(held.authorize(Unread { unread }))
}

/// Marks notifications of the person as read (*Mark as read*): the ones named, or every unread
/// one up to the newest the person has seen (*Mark all as read*). Marking one that is read already changes nothing.
///
/// # Errors
/// `request.invalid` when no notification is named, or too many.
pub async fn read_notifications<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ReadNotifications,
) -> Result<Done, AppError> {
    let actor = ctx.inbox_owner(&input.session_token).await?;
    if let Which::These(ids) = &input.which
        && (ids.is_empty() || ids.len() > AT_ONCE_MAX)
    {
        return Err(ErrorCode::InvalidRequest.into());
    }
    let person = actor.person.id;
    let named = match &input.which {
        Which::These(ids) => json!(ids.iter().map(ToString::to_string).collect::<Vec<_>>()),
        Which::UpTo(id) => json!({ "up_to": id.to_string() }),
    };
    let event = ctx.event(
        by(person),
        entity(RecordKind::Person, person),
        vec![FieldChange {
            field: member::READ.to_owned(),
            before: None,
            after: Some(named),
        }],
    )?;
    let (which, now) = (input.which, ctx.now());
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                match which {
                    Which::These(ids) => {
                        S::mark_notifications_read(transaction, person, &ids, now).await
                    }
                    Which::UpTo(id) => {
                        S::mark_notifications_read_up_to(transaction, person, id, now).await
                    }
                }
                .map(|_| ())
            })
        })
        .await
        .map_err(|error| change_failed::<S>(&error, Stops::NONE))?;
    Ok(Done)
}

/// What a row about a changed work day says: its date and the reason, as the row keeps them.
fn work_day_change_of(changes: &[FieldChange]) -> Option<NotificationWhat> {
    Some(NotificationWhat::WorkDayChanged {
        date: text_set(changes, crate::member::work_day::DATE)?
            .parse()
            .ok()?,
        reason: text_set(changes, crate::member::work_day::REASON).map(str::to_owned),
    })
}

/// What a row about changed work times says: what was done, and for an away time its days. The
/// row keeps no note: the event never held one.
fn work_times_change_of(changes: &[FieldChange]) -> Option<NotificationWhat> {
    use bb_core::wording::WorkTimesEvent;
    let date_of = |value: &serde_json::Value, member: &str| {
        value
            .get(member)?
            .as_str()?
            .parse::<jiff::civil::Date>()
            .ok()
    };
    if let Some(away) = changes
        .iter()
        .find(|change| change.field == crate::member::work_times::AWAY)
    {
        let shown = away.after.as_ref().or(away.before.as_ref())?;
        let event = match (&away.before, &away.after) {
            (None, _) => WorkTimesEvent::AwayEntered,
            (_, None) => WorkTimesEvent::AwayRemoved,
            _ => WorkTimesEvent::AwayChanged,
        };
        return Some(NotificationWhat::WorkTimesChanged {
            event,
            first: date_of(shown, "first"),
            last: date_of(shown, "last"),
        });
    }
    changes
        .iter()
        .any(|change| change.field == crate::member::work_times::USUAL)
        .then_some(NotificationWhat::WorkTimesChanged {
            event: WorkTimesEvent::UsualChanged,
            first: None,
            last: None,
        })
}
