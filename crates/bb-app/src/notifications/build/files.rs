//! The notifications of files (ATT-01, ATT-05, ADR-0032, ADR-0052): a part of the reader of the
//! outbox, kept apart so the reader stays small.
//!
//! A file added to an issue tells the people who follow it. A file held back tells the person who
//! added it (on its issue, for an attachment) and the administrators, who are told only that it
//! happened (the issue may be hidden from them; the security log says where).
//! Files that wait because the scanner gives no usable answer tell the administrators. Nobody can
//! switch these off.

use bb_core::event::DomainEvent;
use bb_core::file_check::CheckState;
use bb_core::id::{AttachmentId, DocumentVersionId, UserId};
use bb_core::issue::Issue;
use bb_core::notification::{NotificationKind, Once};
use bb_policy::Permission;
use bb_policy::guards::people_holding;

use super::{Hears, Keeps, Round, Subject};
use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::files::{check_member, member as file_member};
use crate::history::issue_in;

impl<S: AuthStore> Ctx<'_, S> {
    /// A file added to an issue: the people who follow the issue hear of it. A file added to a
    /// comment is part of the comment, and one taken away or brought back tells nobody.
    pub(super) async fn file_event(
        &self,
        round: &mut Round,
        event: &DomainEvent,
    ) -> Result<(), AppError> {
        let on_a_comment = event
            .changes
            .iter()
            .any(|change| change.field == file_member::COMMENT);
        let added = event
            .changes
            .iter()
            .any(|change| change.field == file_member::FILE);
        if on_a_comment || !added {
            return Ok(());
        }
        let Some(issue_id) = issue_in(&event.changes, file_member::ISSUE, true) else {
            return Ok(());
        };
        let failed = |error| internal::<S>(&error);
        let Some(issue) = self.store().issue(issue_id).await.map_err(failed)? else {
            return Ok(());
        };
        let followers = self.store().followers_of(issue_id).await.map_err(failed)?;
        let hears = followers
            .into_iter()
            .filter(|found| found.since <= event.time)
            .map(|found| Hears {
                person: found.person,
                kinds: vec![Some(NotificationKind::FollowedActivity)],
                follows: true,
                once: Once::Event(event.id),
            })
            .collect();
        let subject = Subject {
            event,
            issue: Some(&issue),
            record: Some(event.entity.id),
            keeps: Keeps::File,
            document: None,
        };
        self.deliver(round, &subject, hears).await
    }

    /// An event of the virus check: a file held back, or files that wait for their check.
    pub(super) async fn file_check_event(
        &self,
        round: &mut Round,
        event: &DomainEvent,
    ) -> Result<(), AppError> {
        let held_back = event.changes.iter().any(|change| {
            change.field == check_member::STATE
                && change.after.as_ref().and_then(|value| value.as_str())
                    == Some(CheckState::HeldBack.code())
        });
        let waiting = event
            .changes
            .iter()
            .any(|change| change.field == check_member::WAITING);
        if held_back {
            self.tell_held_back(round, event).await
        } else if waiting {
            let hears = self
                .administrators_hear(NotificationKind::FilesWaitForCheck, event)
                .await?;
            self.deliver(round, &plain(event), hears).await
        } else {
            Ok(())
        }
    }

    /// A file held back: the person who added it hears of it (on its issue, for an attachment; a
    /// version of a document tells only that it happened), the administrators without either.
    async fn tell_held_back(&self, round: &mut Round, event: &DomainEvent) -> Result<(), AppError> {
        // The person who added it first: an administrator who added it hears of it as theirs.
        if let Some((person, issue)) = self.who_added(event).await? {
            let subject = Subject {
                event,
                issue: issue.as_ref(),
                record: Some(event.entity.id),
                keeps: Keeps::Nothing,
                document: None,
            };
            let hears = vec![Hears {
                person,
                kinds: vec![Some(NotificationKind::FileHeldBack)],
                follows: false,
                once: Once::Event(event.id),
            }];
            self.deliver(round, &subject, hears).await?;
        }
        let administrators = self
            .administrators_hear(NotificationKind::VirusFound, event)
            .await?;
        self.deliver(round, &plain(event), administrators).await
    }

    /// Who added the held-back file of an event, with the issue of an attachment; none when the
    /// record is gone.
    async fn who_added(
        &self,
        event: &DomainEvent,
    ) -> Result<Option<(UserId, Option<Issue>)>, AppError> {
        let failed = |error| internal::<S>(&error);
        let of_a_version = event
            .changes
            .iter()
            .any(|change| change.field == check_member::DOCUMENT);
        if of_a_version {
            let Ok(id) = DocumentVersionId::from_bytes(event.entity.id.to_bytes()) else {
                return Ok(None);
            };
            let version = self.store().document_version(id).await.map_err(failed)?;
            return Ok(version.map(|version| (version.author, None)));
        }
        let Ok(id) = AttachmentId::from_bytes(event.entity.id.to_bytes()) else {
            return Ok(None);
        };
        let Some(attachment) = self.store().attachment(id).await.map_err(failed)? else {
            return Ok(None);
        };
        let issue = self.store().issue(attachment.issue).await.map_err(failed)?;
        Ok(issue.map(|issue| (attachment.added_by, Some(issue))))
    }

    /// The administrators, who hold *Change organization settings* for the whole organization,
    /// each hearing of `event` as `kind`.
    pub(super) async fn administrators_hear(
        &self,
        kind: NotificationKind,
        event: &DomainEvent,
    ) -> Result<Vec<Hears>, AppError> {
        let state = self
            .store()
            .organization_state()
            .await
            .map_err(|error| internal::<S>(&error))?;
        Ok(
            people_holding(&state, &[Permission::ChangeOrganizationSettings])
                .into_iter()
                .map(|person| Hears {
                    person,
                    kinds: vec![Some(kind)],
                    follows: false,
                    once: Once::Event(event.id),
                })
                .collect(),
        )
    }
}

/// What a notice of the whole server is about: no issue, only the record of the event.
pub(super) fn plain(event: &DomainEvent) -> Subject<'_> {
    Subject {
        event,
        issue: None,
        record: Some(event.entity.id),
        keeps: Keeps::Nothing,
        document: None,
    }
}
