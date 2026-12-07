//! Recording an open (CFG-03, ADR-0050, decision 6). The change runs under the lock of the person's
//! list: the open and the trim to the last few are one step, so two opens at once cannot leave more.

use bb_core::ErrorCode;
use bb_core::event::{FieldChange, RecordKind};
use bb_core::id::EntityId;
use bb_core::recently_opened::OpenedKind;
use serde_json::json;

use super::types::OpenRequest;
use crate::auth::{AppError, AuthStore, Ctx, Done, Stops, by, change_failed, entity};
use crate::documents::Entry;
use crate::member::opened as member;

/// Records that the person opened an issue or a page or file they see. Opening what they opened
/// before moves it to the front and writes the same list again.
///
/// # Errors
/// `resource.not-found` for something that is not there or that the person may not see: nothing is
/// recorded then, and the answer is the same for both.
pub async fn open_item<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: OpenRequest,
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
    let kind = input.kind;
    let at = ctx.now();
    // The event says that the person opened one thing of a kind, not which: what a person read is
    // kept in their own short list only.
    let event = ctx.event(
        by(person),
        entity(RecordKind::RecentlyOpened, person),
        vec![FieldChange {
            field: member::OPENED.to_owned(),
            before: None,
            after: Some(json!({"kind": kind.code()})),
        }],
    )?;
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_opened_of(transaction, person).await?;
                S::put_opened(transaction, person, kind, target, at).await
            })
        })
        .await
        .map_err(|error| change_failed::<S>(&error, Stops::NONE))?;
    Ok(Done)
}
