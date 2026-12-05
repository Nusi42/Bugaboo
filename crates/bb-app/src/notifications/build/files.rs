//! The notifications of files added to issues (ATT-01): a part of the reader of the outbox, kept
//! apart so the reader stays small.

use bb_core::event::DomainEvent;
use bb_core::notification::{NotificationKind, Once};

use super::{Hears, Keeps, Round, Subject};
use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::files::member as file_member;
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
        };
        self.deliver(round, &subject, hears).await
    }
}
