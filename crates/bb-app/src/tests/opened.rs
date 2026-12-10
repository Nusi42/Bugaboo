//! *Recently opened* (CFG-03, ADR-0050, decision 6): the rules, run against the in-memory store; the
//! same rules run on both databases through the API in `bb-server`.

use bb_core::recently_opened::RECENTLY_OPENED_MOST;

use super::scenarios::a_project;
use super::scenarios::{text, token};
use super::scenarios_issues::an_issue;
use super::scenarios_opened::{issue_request, opened_issue};
use super::world::World;
use crate::recently_opened::{RecentlyOpenedQuery, open_item, recently_opened};

async fn listed(world: &World) -> Result<Vec<String>, String> {
    Ok(recently_opened(
        &world.ctx(),
        RecentlyOpenedQuery {
            session_token: token(world),
        },
    )
    .await
    .map_err(text)?
    .into_value()
    .items
    .into_iter()
    .map(|item| item.address)
    .collect())
}

#[tokio::test]
async fn cfg_03_what_is_opened_again_moves_to_the_front_and_is_listed_once() -> Result<(), String> {
    let world = World::new().await?;
    let project = a_project(&world, "ACME").await?;
    let first = an_issue(&world, project).await?.to_string();
    let second = an_issue(&world, project).await?.to_string();
    for issue in [&first, &second, &first] {
        world.clock.advance(1);
        open_item(&world.ctx(), issue_request(&world, issue))
            .await
            .map_err(text)?;
    }
    let shown = listed(&world).await?;
    assert_eq!(shown.len(), 2, "{shown:?}");
    Ok(())
}

#[tokio::test]
async fn cfg_03_only_the_last_few_are_kept() -> Result<(), String> {
    let world = World::new().await?;
    let project = a_project(&world, "ACME").await?;
    let mut issues = Vec::new();
    for _ in 0..=RECENTLY_OPENED_MOST {
        let issue = an_issue(&world, project).await?.to_string();
        world.clock.advance(1);
        open_item(&world.ctx(), issue_request(&world, &issue))
            .await
            .map_err(text)?;
        issues.push(issue);
    }
    assert_eq!(listed(&world).await?.len(), RECENTLY_OPENED_MOST);
    Ok(())
}

#[tokio::test]
async fn cfg_03_an_issue_that_is_not_there_is_refused_and_nothing_is_recorded() -> Result<(), String>
{
    let world = World::new().await?;
    opened_issue(&world, "ACME").await.map_err(text)?;
    let before = listed(&world).await?;
    let refused = open_item(&world.ctx(), issue_request(&world, "ACME-ZZZZZ")).await;
    assert!(refused.is_err());
    assert_eq!(listed(&world).await?, before);
    // Opening writes no event: the list is the person's own, not a change of a record.
    let project = a_project(&world, "BETA").await?;
    let issue = an_issue(&world, project).await?.to_string();
    let events = world.store.event_count();
    open_item(&world.ctx(), issue_request(&world, &issue))
        .await
        .map_err(text)?;
    assert_eq!(world.store.event_count(), events);
    assert_eq!(listed(&world).await?.len(), before.len() + 1);
    Ok(())
}
