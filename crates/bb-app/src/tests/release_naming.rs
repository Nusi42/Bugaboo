//! Naming a release the person may not know (ISS-08, ADR-0049, decisions 1 and 3): it is refused
//! like a release that does not exist, whether the issue already holds it or not, so a change
//! cannot find out what an issue holds that the person does not see. What the person's form sends,
//! the releases they see, still saves, and the ones they do not see stay where they were.

use bb_core::ErrorCode;
use bb_core::given::SetTo;
use bb_core::id::ReleaseId;

use super::release_sight::{Split, split};
use super::releases::{a_release, refused, seen};
use super::world::Outcome;
use crate::auth::AppError;
use crate::issues::{ChangeIssue, IssueView, change_issue};

#[tokio::test]
async fn iss_08_naming_a_release_the_person_may_not_know_answers_alike_held_or_not() -> Outcome {
    let split = split().await?;
    // The release of APP the issue holds, another of APP it does not, and an ID of no release.
    let other = a_release(&split.world, "APP", "Sunbeam").await?.id;
    let none = ReleaseId::generate(&mut split.world.ctx().ids()).map_err(super::scenarios::text)?;
    for named in [split.top, other, none] {
        refused(
            tea_names(&split, Some(vec![split.web, named]), None).await,
            ErrorCode::ReleaseNotOffered,
        );
        refused(
            tea_names(&split, Some(vec![named]), None).await,
            ErrorCode::ReleaseNotOffered,
        );
        refused(
            tea_names(&split, None, Some(SetTo::Value(named))).await,
            ErrorCode::ReleaseNotOffered,
        );
    }
    // Nothing changed.
    let ada = seen(&split.world, split.issue).await?;
    assert_eq!(found_ids(&ada), [split.top]);
    assert_eq!(ada.planned_for_release.map(|each| each.id), Some(split.top));
    Ok(())
}

#[tokio::test]
async fn iss_08_an_issue_that_holds_a_release_the_person_may_not_know_still_saves() -> Outcome {
    let split = split().await?;
    // What her form sends: the title, and the releases she sees (none of them yet).
    let saved = save_as_tea(&split, "Crash on start", Vec::new(), SetTo::Nothing).await?;
    assert_eq!(saved.title, "Crash on start");
    let ada = seen(&split.world, split.issue).await?;
    assert_eq!(found_ids(&ada), [split.top]);
    assert_eq!(ada.planned_for_release.map(|each| each.id), Some(split.top));
    // With a release she sees in both fields: hers joins after the one she does not see, and takes
    // the place of the planned one, as before.
    save_as_tea(
        &split,
        "Crash on start",
        vec![split.web],
        SetTo::Value(split.web),
    )
    .await?;
    let ada = seen(&split.world, split.issue).await?;
    assert_eq!(found_ids(&ada), [split.top, split.web]);
    assert_eq!(ada.planned_for_release.map(|each| each.id), Some(split.web));
    // And again with what her form shows now: nothing moves.
    save_as_tea(
        &split,
        "Crash at start",
        vec![split.web],
        SetTo::Value(split.web),
    )
    .await?;
    assert_eq!(
        found_ids(&seen(&split.world, split.issue).await?),
        [split.top, split.web]
    );
    Ok(())
}

/// The IDs of *Found in release* as the view has them.
fn found_ids(view: &IssueView) -> Vec<ReleaseId> {
    view.found_in_release
        .clone()
        .unwrap_or_default()
        .iter()
        .map(|each| each.id)
        .collect()
}

/// Saves the issue as Tea's form does: the title and both release fields as she sees them.
async fn save_as_tea(
    split: &Split,
    title: &str,
    found: Vec<ReleaseId>,
    planned: SetTo<ReleaseId>,
) -> Result<IssueView, String> {
    let version = seen(&split.world, split.issue).await?.version;
    Ok(change_issue::<_, IssueView>(
        &split.world.ctx(),
        ChangeIssue {
            title: Some(title.to_owned()),
            found_in_release: Some(found),
            planned_for_release: Some(planned),
            ..ChangeIssue::of(&split.tea.session_token, split.issue.to_string(), version)
        },
    )
    .await
    .map_err(super::scenarios::text)?
    .into_value())
}

/// Tea names releases in a change of the issue, as the API takes it.
async fn tea_names(
    split: &Split,
    found: Option<Vec<ReleaseId>>,
    planned: Option<SetTo<ReleaseId>>,
) -> Result<IssueView, AppError> {
    let version = seen(&split.world, split.issue)
        .await
        .map_err(AppError::Internal)?
        .version;
    Ok(change_issue::<_, IssueView>(
        &split.world.ctx(),
        ChangeIssue {
            found_in_release: found,
            planned_for_release: planned,
            ..ChangeIssue::of(&split.tea.session_token, split.issue.to_string(), version)
        },
    )
    .await?
    .into_value())
}
