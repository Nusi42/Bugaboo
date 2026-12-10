//! Noting an open (CFG-03, ADR-0050, decision 6). *Recently opened* is the person's own short list, not a change of
//! the organization's records: no event and no outbox row is written, so there is no timeline of what a person opened
//! (the row itself is the only record, and at most ten of them are kept). The input is a `Query` as that of a draft is.
//! The store notes it in one step under the lock of the person's lists: the row moves to the front and what falls
//! beyond the tenth goes, so two opens at once cannot leave more.

use bb_core::ErrorCode;
use bb_core::id::EntityId;
use bb_core::recently_opened::OpenedKind;

use super::types::NoteOpenedQuery;
use crate::auth::{AppError, AuthStore, Ctx, Done, internal};
use crate::documents::Entry;

/// Notes that the person opened an issue or a page or file they see. Opening what they opened before moves it to the
/// front.
///
/// # Errors
/// `resource.not-found` for something that is not there or that the person may not see: nothing is noted then, and
/// the answer is the same for both.
pub async fn open_item<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: NoteOpenedQuery,
) -> Result<Done, AppError> {
    let actor = ctx.inbox_owner(&input.session_token).await?;
    let person = actor.person.id;
    let target: EntityId = match input.kind {
        OpenedKind::Issue => {
            let (issue, _) = ctx.visible_issue(&actor, &input.target).await?;
            issue.id.into()
        }
        OpenedKind::Document => {
            let project = input.project.as_deref().ok_or(ErrorCode::NotFound)?;
            match ctx.entry_seen_at(&actor, project, &input.target).await? {
                Some(Entry::Document(document)) => document.id.into(),
                _ => return Err(ErrorCode::NotFound.into()),
            }
        }
    };
    ctx.store()
        .note_opened(person, input.kind, target, ctx.now())
        .await
        .map_err(|error| internal::<S>(&error))?;
    Ok(Done)
}
