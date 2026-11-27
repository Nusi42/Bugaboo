//! The time of an issue and of a project (TIME-03, PRIV-13): what the use case hands the store and
//! what it makes of the answer, against the fake of the port of time spent. That the compiled search
//! counts only the issues the reader sees and every level below an issue is tested on both
//! databases in `bb-store`.

use bb_core::ErrorCode;
use bb_core::access::FieldLevel;
use bb_core::fields::{Field, FieldKey};
use bb_core::given::SetTo;
use bb_core::id::IssueId;
use bb_core::time::{Minutes, TimeLeft};
use serde_json::json;

use super::scenarios::{a_project, token};
use super::scenarios_issues::change_of;
use super::scenarios_time::an_entry;
use super::search_fields::{bob_with_a_role, every_field, set_field};
use super::search_run::{asked, hit, issue_of};
use super::world::{Outcome, World};
use crate::auth::AppError;
use crate::issues::{ChangeIssue, ChangedIssue, change_issue};
use crate::search::{
    GroupKey, GroupOrder, ReadableWhere, SearchScope, SearchTotalsQuery, Sum, Total, search,
    search_totals,
};
use crate::time::totals::{IssueTimeQuery, ProjectTimeQuery, issue_time, project_time};

const fn minutes(count: u32) -> Minutes {
    Minutes::new(count)
}

/// Gives the issue an estimate, as a person does.
async fn estimate(world: &World, issue: IssueId, estimated: u32) -> Result<(), String> {
    change_issue::<_, ChangedIssue>(
        &world.ctx(),
        ChangeIssue {
            estimated_time: Some(SetTo::Value(minutes(estimated))),
            ..change_of(&token(world), issue, 1)
        },
    )
    .await
    .map(drop)
    .map_err(|error| error.to_string())
}

/// A project with an issue estimated at 4 hours with 80 minutes spent, and below it what the
/// compiled search finds: one sub-issue, 10 hours estimated, 5 hours left and 100 minutes spent in
/// total.
async fn an_issue_with_sub_issues(world: &World) -> Result<IssueId, String> {
    let project = a_project(world, "ACME").await?;
    let issue = issue_of(world, project).await?;
    estimate(world, issue.id, 240).await?;
    let sub = issue_of(world, project).await?;
    an_entry(world, issue.id, 80).await?;
    an_entry(world, sub.id, 100).await?;
    let mut shared = world.store.lock();
    // The compiled search finds the sub-issue in the project of the issue.
    shared.search_totals = super::fake_search::counted(vec![(GroupKey::Project(project), 1)]);
    shared.search_hits = vec![hit(sub)];
    shared.search_totals.all = Total {
        issues: 1,
        sums: [600, 300, 100]
            .map(|sum| Sum {
                sum: Some(sum),
                valued: 1,
            })
            .to_vec(),
    };
    shared.searches.clear();
    Ok(issue.id)
}

#[tokio::test]
async fn time_03_an_issue_shows_its_own_numbers_and_the_totals_with_its_sub_issues() -> Outcome {
    let world = World::new().await?;
    let issue = an_issue_with_sub_issues(&world).await?;
    let time = issue_time(
        &world.ctx(),
        IssueTimeQuery {
            session_token: token(&world),
            issue: issue.to_string(),
        },
    )
    .await
    .map_err(|error| error.to_string())?
    .into_value();
    assert_eq!(time.estimated_time, Some(minutes(240)));
    assert_eq!(time.time_left, Some(TimeLeft::WorkedOut(minutes(160))));
    assert_eq!(time.time_spent, Some(minutes(80)));
    let with = time
        .with_sub_issues
        .ok_or("no totals with the sub-issues")?;
    assert_eq!(with.estimated_time, Some(minutes(840)));
    assert_eq!(with.time_left, Some(minutes(460)));
    assert_eq!(with.time_spent, Some(minutes(180)));
    // The totals are the compiled search of the sub-issues, with the reader's sight in it: one
    // statement for the projects they are in and one for the three lengths, which reads each
    // issue once.
    let searches = world.store.lock().searches.clone();
    assert_eq!(searches.len(), 2);
    assert!(searches.iter().all(|request| !request.sight.all.is_empty()));
    Ok(())
}

#[tokio::test]
async fn time_03_an_issue_without_sub_issues_has_no_totals() -> Outcome {
    let world = World::new().await?;
    let issue = an_issue_with_sub_issues(&world).await?;
    world.store.lock().search_totals.all = Total::default();
    let time = issue_time(
        &world.ctx(),
        IssueTimeQuery {
            session_token: token(&world),
            issue: issue.to_string(),
        },
    )
    .await
    .map_err(|error| error.to_string())?;
    let shown = time.masked_value().map_err(|error| error.to_string())?;
    assert_eq!(shown["with_sub_issues"], json!(null));
    assert_eq!(shown["estimated_time"], json!(240));
    Ok(())
}

#[tokio::test]
async fn priv_13_a_total_of_a_field_the_reader_may_not_read_is_not_shown() -> Outcome {
    let world = World::new().await?;
    let issue = an_issue_with_sub_issues(&world).await?;
    let shown: Vec<FieldKey> = every_field()
        .into_iter()
        .filter(|field| *field != Field::TimeSpent.into())
        .collect();
    let (bob, _) = bob_with_a_role(&world, &shown).await?;
    world.store.lock().searches.clear();
    let time = issue_time(
        &world.ctx(),
        IssueTimeQuery {
            session_token: bob,
            issue: issue.to_string(),
        },
    )
    .await
    .map_err(|error| error.to_string())?;
    let shown = time.masked_value().map_err(|error| error.to_string())?;
    assert!(shown.get("time_spent").is_none(), "{shown}");
    assert!(
        shown["with_sub_issues"].get("time_spent").is_none(),
        "{shown}"
    );
    assert_eq!(shown["with_sub_issues"]["estimated_time"], json!(840));
    // Only the projects and the lengths were read, and the total of a field the reader may not
    // read is not shown, whatever the store summed.
    assert_eq!(world.store.lock().searches.len(), 2);
    Ok(())
}

#[tokio::test]
async fn priv_13_the_totals_of_a_project_the_reader_cannot_see_answer_like_a_missing_one() -> Outcome
{
    let world = World::new().await?;
    an_issue_with_sub_issues(&world).await?;
    let (bob, _) = bob_with_a_role(&world, &[]).await?;
    let missing = project_time(
        &world.ctx(),
        ProjectTimeQuery {
            session_token: bob,
            project: "NOWHERE".to_owned(),
        },
    )
    .await;
    assert!(matches!(
        missing,
        Err(AppError::Refused(ErrorCode::NotFound))
    ));
    let totals = project_time(
        &world.ctx(),
        ProjectTimeQuery {
            session_token: token(&world),
            project: "ACME".to_owned(),
        },
    )
    .await
    .map_err(|error| error.to_string())?
    .into_value();
    assert_eq!(totals.estimated_time, Some(minutes(600)));
    assert_eq!(totals.time_spent, Some(minutes(100)));
    Ok(())
}

#[tokio::test]
async fn qry_05_a_hidden_time_field_answers_like_an_unknown_field() -> Outcome {
    for hidden in [Field::EstimatedTime, Field::TimeLeft, Field::TimeSpent] {
        let world = World::new().await?;
        a_project(&world, "ACME").await?;
        let shown: Vec<FieldKey> = every_field()
            .into_iter()
            .filter(|field| *field != hidden.into())
            .collect();
        let (bob, _) = bob_with_a_role(&world, &shown).await?;
        let mistake = |text: String| {
            let (world, bob) = (&world, bob.clone());
            async move {
                match search(&world.ctx(), asked(&bob, &text)).await {
                    Err(AppError::Mistakes(found)) => Ok(found),
                    other => Err(format!("{text}: {other:?}")),
                }
            }
        };
        let name = hidden.search_word();
        let unknown = mistake("nonsense is 2 hours".to_owned()).await?;
        for text in [
            format!("{name} > 2 hours"),
            format!("sort by {name}"),
            format!("{name} is empty"),
        ] {
            let found = mistake(text.clone()).await?;
            assert_eq!(found[0].key, unknown[0].key, "{text}");
        }
        assert!(world.store.lock().searches.is_empty());
    }
    Ok(())
}

#[tokio::test]
async fn time_03_time_spent_is_searchable_in_hours_and_minutes() -> Outcome {
    let world = World::new().await?;
    a_project(&world, "ACME").await?;
    let admin = token(&world);
    for text in [
        "time spent > 1 hour 30 minutes",
        "estimated time <= 45 minutes sort by time left, highest first",
        "time left is empty",
    ] {
        search(&world.ctx(), asked(&admin, text))
            .await
            .map_err(|error| format!("{text}: {error}"))?;
    }
    // A bare number is no length of time: a mistake that shows how to write one.
    match search(&world.ctx(), asked(&admin, "time spent > 90")).await {
        Err(AppError::Mistakes(found)) => {
            assert_eq!(found[0].key, "search.mistake.wrong-duration");
        }
        other => return Err(format!("a bare number: {other:?}").into()),
    }
    assert_eq!(world.store.lock().searches.len(), 3);
    Ok(())
}

/// Where the reader may read each sum that `session` asks the totals of a search for, as the use
/// case hands it to the store.
async fn readable_sums(
    world: &World,
    session: String,
    sums: &[&str],
) -> Result<Vec<ReadableWhere>, String> {
    search_totals(
        &world.ctx(),
        SearchTotalsQuery {
            session_token: session,
            text: String::new(),
            scope: SearchScope::Everywhere,
            by: Some("priority".to_owned()),
            sums: sums.iter().map(|sum| (*sum).to_owned()).collect(),
            order: GroupOrder::Key,
            cursor: None,
        },
    )
    .await
    .map_err(|error| error.to_string())?;
    Ok(world
        .store
        .lock()
        .totals_asked
        .last()
        .map(|asked| asked.sums.iter().map(|sum| sum.readable.clone()).collect())
        .unwrap_or_default())
}

/// A length that the reader may read on every issue the search looks at is added up everywhere,
/// not with the list of every place: on PostgreSQL a statement prepared once compares the project
/// of each issue with each place of such a list, which made the totals of the biggest project of
/// 1 M issues four times slower (PRIV-13, PERF-01).
#[tokio::test]
async fn qry_08_a_length_readable_everywhere_is_added_up_without_the_places() -> Outcome {
    let world = World::new().await?;
    an_issue_with_sub_issues(&world).await?;
    let sums = ["estimated", "time_left", "time_spent"];
    assert_eq!(
        readable_sums(&world, token(&world), &sums).await?,
        vec![ReadableWhere::Everywhere; 3]
    );
    Ok(())
}

/// A length the reader may not read in one project is added up only in the places where they may
/// (PRIV-13).
#[tokio::test]
async fn priv_13_a_length_hidden_in_one_project_is_added_up_only_where_it_is_readable() -> Outcome {
    let world = World::new().await?;
    an_issue_with_sub_issues(&world).await?;
    let hidden_in = a_project(&world, "BETA").await?;
    let (bob, role) = bob_with_a_role(&world, &every_field()).await?;
    set_field(
        &world,
        role,
        Some(hidden_in),
        Field::EstimatedTime.into(),
        Some(FieldLevel::Hidden),
    )
    .await?;
    let readable = readable_sums(&world, bob, &["estimated"]).await?;
    let [ReadableWhere::In(places)] = readable.as_slice() else {
        return Err(format!("not added up by its places: {readable:?}").into());
    };
    assert!(!places.is_empty());
    assert!(
        places.iter().all(|place| place.project != hidden_in),
        "{places:?}"
    );
    Ok(())
}
