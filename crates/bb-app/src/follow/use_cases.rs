//! *Follow*, *Following* and *Followers 3* (ISS-07). Anybody who sees an issue may follow it. The
//! names of the followers are shown as the kind of people information *Followers* says.

use bb_core::ErrorCode;
use bb_core::access::PeopleLevel;
use bb_core::follow::Follower;
use bb_core::id::{IssueId, UserId};
use bb_core::paging::window;
use bb_core::people_kinds::PeopleKind;
use bb_policy::{Authorized, PeopleContext};

use super::followed::Followed;
use super::types::{
    FollowIssue, Followers, FollowersQuery, FollowingQuery, FollowingState, UnfollowIssue,
};
use crate::auth::{AppError, AuthStore, Ctx, Done, by, internal};

impl<S: AuthStore> Ctx<'_, S> {
    /// The row of `person` among the followers of `issue`, if they follow it.
    async fn follows(&self, issue: IssueId, person: UserId) -> Result<Option<Follower>, AppError> {
        Ok(self
            .store()
            .followers_of(issue)
            .await
            .map_err(|error| internal::<S>(&error))?
            .into_iter()
            .find(|follower| follower.person == person))
    }
}

/// Creates the person a follower of the issue. Following an issue already followed changes nothing
/// and writes no event.
///
/// # Errors
/// `resource.not-found` for an issue that does not exist, is in the trash or that the person may
/// not see.
pub async fn follow_issue<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: FollowIssue,
) -> Result<Done, AppError> {
    let actor = ctx.inbox_owner(&input.session_token).await?;
    let (issue, _) = ctx.visible_issue(&actor, &input.issue).await?;
    let (followed, person) = (Followed::Issue(issue.id), actor.person.id);
    if let Some(change) = ctx
        .following_change(followed, person, true, by(person))
        .await?
    {
        change.record_change(ctx.store()).await?;
    }
    Ok(Done)
}

/// Takes the person out of the followers of the issue. Not following changes nothing and writes
/// no event.
///
/// # Errors
/// `resource.not-found` for an issue that does not exist, is in the trash or that the person may
/// not see.
pub async fn unfollow_issue<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: UnfollowIssue,
) -> Result<Done, AppError> {
    let actor = ctx.inbox_owner(&input.session_token).await?;
    let (issue, _) = ctx.visible_issue(&actor, &input.issue).await?;
    let (followed, person) = (Followed::Issue(issue.id), actor.person.id);
    if let Some(change) = ctx
        .following_change(followed, person, false, by(person))
        .await?
    {
        change.record_change(ctx.store()).await?;
    }
    Ok(Done)
}

/// Whether the person follows the issue, and why. It is the person's own state, so only a session
/// reaches it (an access key is turned away, ADR-0025, decision 8).
///
/// # Errors
/// `resource.not-found` for an issue that does not exist, is in the trash or that the person may
/// not see.
pub async fn following<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: FollowingQuery,
) -> Result<Authorized<FollowingState>, AppError> {
    let actor = ctx.inbox_owner(&input.session_token).await?;
    let (issue, held) = ctx.visible_issue(&actor, &input.issue).await?;
    let mine = ctx.follows(issue.id, actor.person.id).await?;
    Ok(held.authorize(FollowingState {
        following: mine.is_some(),
        reason: mine.map(|follower| follower.reason),
    }))
}

/// Who follows the issue, a page at a time, each as the kind *Followers* says for the viewer. When
/// the kind is hidden for the viewer the list is left out with its length: no items, no cursor.
///
/// # Errors
/// `resource.not-found` for an issue that does not exist, is in the trash or that the person may
/// not see, `request.invalid` for a cursor that is not one.
pub async fn followers<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: FollowersQuery,
) -> Result<Authorized<Followers>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (issue, held) = ctx.visible_issue(&actor, &input.issue).await?;
    let hidden =
        held.people_level(PeopleKind::Followers, PeopleContext::Ordinary) == PeopleLevel::Hidden;
    let all = if hidden {
        Vec::new()
    } else {
        ctx.store()
            .followers_of(issue.id)
            .await
            .map_err(|error| internal::<S>(&error))?
    };
    let page = window(all.len(), input.cursor.as_deref(), input.limit)
        .ok_or(AppError::Refused(ErrorCode::InvalidRequest))?;
    let mut items = Vec::with_capacity(page.end - page.start);
    for follower in &all[page.start..page.end] {
        items.push(
            ctx.person_ref(
                &held,
                PeopleKind::Followers,
                PeopleContext::Ordinary,
                follower.person,
            )
            .await?,
        );
    }
    Ok(held.authorize(Followers {
        items,
        next_cursor: page.next,
    }))
}
