//! *Follow* of a page or a file (ISS-07, ADR-0033, amendment 2026-12-04): anybody who sees a
//! document may follow it and hears of each new version, rename and move, batched as for an issue;
//! the person who makes a page follows it from the start (`write.rs`). The flow and the event are
//! the ones of following an issue (`follow/followed.rs`).

use bb_core::id::UserId;

use crate::auth::{AppError, AuthStore, Ctx, Done, by};
use crate::follow::Followed;

/// Follow a document, or stop following it.
pub struct FollowDocument {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the document.
    pub document: String,
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The document a person asks to follow or to stop following, when they see it, and the
    /// person. Only a session reaches it: it is the person's own state.
    async fn followed(&self, input: &FollowDocument) -> Result<(Followed, UserId), AppError> {
        let actor = self.inbox_owner(&input.session_token).await?;
        let reached = self.documents_of(&actor, &input.project, None).await?;
        let document = self
            .document_named(&reached.seen.sight, &input.document)
            .await?;
        Ok((Followed::Document(document.id), actor.person.id))
    }
}

/// Makes the person a follower of the document, as `follow_issue` does for an issue. Following a
/// document followed already changes nothing and writes no event.
///
/// # Errors
/// `resource.not-found` for a document the person does not see or that is in the trash.
pub async fn follow_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: FollowDocument,
) -> Result<Done, AppError> {
    let (followed, person) = ctx.followed(&input).await?;
    if let Some(change) = ctx
        .following_change(followed, person, true, by(person))
        .await?
    {
        change.record_change(ctx.store()).await?;
    }
    Ok(Done)
}

/// Takes the person out of the followers of the document. Not following changes nothing and
/// writes no event.
///
/// # Errors
/// `resource.not-found` for a document the person does not see or that is in the trash.
pub async fn unfollow_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: FollowDocument,
) -> Result<Done, AppError> {
    let (followed, person) = ctx.followed(&input).await?;
    if let Some(change) = ctx
        .following_change(followed, person, false, by(person))
        .await?
    {
        change.record_change(ctx.store()).await?;
    }
    Ok(Done)
}
