//! The order by a field that names an issue on both databases (QRY-05, ISS-01a): the issue it names
//! is placed by its readable ID in the one order of readable IDs, the short name of its project
//! first, then a counting number by its value (`ACME-9` before `ACME-10`), then a random code. A
//! page that ends inside this order goes on where it ended.

use bb_app::access::PolicyStore as _;
use bb_app::issues::IssueStore as _;
use bb_app::ports::ChangeStore;
use bb_app::relations::RelationStore as _;
use bb_app::search::{ProjectLink, SearchRequest, SearchStore as _};
use bb_core::id::ProjectId;
use bb_core::readable_id::IssueCode;
use bb_core::relation::IssueParent;
use bb_testing::{Failure, TestResult, each_database};

use super::tests::{Data, project_row, request, seed};
use super::tests_more::titles_of;
use crate::AuthStorage;
use crate::test_support::{at, event, fixture, issue};

/// Under ACME-9, ACME-10 and ACME-K7Q2X sits one child each, and under AC-11 of the project AC
/// (whose short name comes before ACME) one more.
async fn with_parents(storage: &AuthStorage, data: &mut Data) -> Result<ProjectId, Failure> {
    let other = ProjectId::generate(&mut data.source)?;
    let parent = |data: &mut Data, project, code: IssueCode| {
        let mut made = issue(&mut data.source, project, data.issue_type, 1);
        made.code = code;
        made.title = format!("Parent {}", made.code.as_str());
        made
    };
    let parents = [
        parent(data, data.project, IssueCode::counting(10)),
        parent(data, data.project, IssueCode::counting(9)),
        parent(data, data.project, IssueCode::new("K7Q2X")?),
        parent(data, other, IssueCode::counting(11)),
    ];
    let mut children = Vec::new();
    for (number, (title, above)) in (20..).zip(
        ["Under ten", "Under nine", "Under random", "Under AC"]
            .iter()
            .zip(&parents),
    ) {
        let mut child = issue(&mut data.source, above.project, data.issue_type, number);
        child.title = (*title).to_owned();
        children.push((child, above.id));
    }
    let me = data.me;
    ChangeStore::record_change(storage, &event(&mut data.source, 9), move |tx| {
        Box::pin(async move {
            AuthStorage::insert_project(tx, &project_row(other, "AC")).await?;
            for each in &parents {
                AuthStorage::insert_issue(tx, each, &[]).await?;
            }
            for (child, above) in &children {
                AuthStorage::insert_issue(tx, child, &[]).await?;
                AuthStorage::set_issue_parent(
                    tx,
                    &IssueParent {
                        child: child.id,
                        parent: *above,
                        set_by: me,
                        set_at: at(0),
                    },
                )
                .await?;
            }
            Ok(())
        })
    })
    .await?;
    Ok(other)
}

/// The request for the text, with the project AC in sight too.
fn asked(
    data: &Data,
    other: ProjectId,
    text: &str,
    after: Option<bb_core::id::IssueId>,
    limit: u64,
) -> Result<SearchRequest, Failure> {
    let mut request = request(data, text, after, limit);
    request.sight.all.push(other);
    request.projects.push(ProjectLink {
        id: other,
        parent: None,
        short_name: "AC".parse()?,
    });
    Ok(request)
}

#[tokio::test]
async fn qry_05_the_order_by_a_parent_follows_the_readable_ids_and_pages_through_it() -> TestResult
{
    each_database("search_order_by_readable_id", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut data = seed(storage).await;
        let other = with_parents(storage, &mut data).await?;
        let under = |titles: Vec<String>| -> Vec<String> {
            titles
                .into_iter()
                .filter(|title| {
                    title.starts_with("Under") || title == "Docs typo" || title == "Crash on save"
                })
                .collect()
        };
        let up = under(
            titles_of(
                storage,
                &asked(&data, other, "sort by parent, title", None, 100)?,
            )
            .await?,
        );
        assert_eq!(
            up,
            [
                "Under AC",
                "Docs typo",
                "Crash on save",
                "Under nine",
                "Under ten",
                "Under random"
            ]
        );
        let whole = titles_of(
            storage,
            &asked(&data, other, "sort by parent Z to A, title", None, 100)?,
        )
        .await?;
        assert_eq!(
            under(whole.clone()),
            [
                "Under random",
                "Under ten",
                "Under nine",
                "Crash on save",
                "Docs typo",
                "Under AC"
            ]
        );
        // A page of two at a time walks the same issues in the same order, each once.
        let mut walked = Vec::new();
        let mut after = None;
        loop {
            let hits = storage
                .search_page(&asked(
                    &data,
                    other,
                    "sort by parent Z to A, title",
                    after,
                    2,
                )?)
                .await
                .map_err(|error| format!("{error:?}"))?;
            after = hits.last().map(|hit| hit.issue.id);
            let full = hits.len() == 2;
            walked.extend(hits.into_iter().map(|hit| hit.issue.title));
            if !full {
                break;
            }
        }
        assert_eq!(walked, whole);
        Ok(())
    })
    .await
}
