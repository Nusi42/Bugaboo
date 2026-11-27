//! What the ready-made boxes ask, over HTTP on SQLite and PostgreSQL (CFG-03, UX §4.10): each says
//! what it asks, and the answers (a project the person sees, a release offered there) are written
//! into its search, so it reads only them; a release without a project, a project the person does
//! not see and a release not offered there are refused.

use axum::http::StatusCode;
use bb_app::access::StartingRole;
use bb_core::dashboard::{READY_MADE_BOXES, ReadyMade};
use bb_testing::{Failure, TestResult, each_database};
use serde_json::Value;

use super::dashboards_http::{DASHBOARDS, project};
use super::http::Browser;
use super::http::rig_and_app;
use super::issues_site::{Site, ok};
use super::releases_http::{issue_in, plan_for, release};

/// The ready-made boxes with the answers of `query` (`?project=…&release=…`, or nothing).
async fn ready_made(browser: &mut Browser, query: &str) -> Result<Vec<Value>, Failure> {
    let listed = browser
        .send(
            "GET",
            &format!("{DASHBOARDS}/ready-made-boxes{query}"),
            None,
        )
        .await?;
    Ok(ok(&listed)?["boxes"]
        .as_array()
        .cloned()
        .unwrap_or_default())
}

/// The box of the ready-made entry `which`, as a preview asks for it.
fn body_of(items: &[Value], which: ReadyMade) -> Value {
    let mut body = items
        .iter()
        .find(|item| item["which"] == which.code())
        .map(|item| item["box"].clone())
        .unwrap_or_default();
    if let Some(fields) = body.as_object_mut() {
        fields.remove("id");
        fields.retain(|_, value| !value.is_null());
    }
    body
}

/// The issues whose changes a box of *Recent changes* answers, each once, in order.
fn changed_issues(answer: &Value) -> Vec<String> {
    let mut keys: Vec<String> = answer["changes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|change| change["issue"].as_str().map(str::to_owned))
        .collect();
    keys.sort();
    keys.dedup();
    keys
}

/// `keys` in order.
fn sorted(mut keys: Vec<String>) -> Vec<String> {
    keys.sort();
    keys
}

/// What a box would answer for `browser`.
async fn preview(browser: &mut Browser, body: Value) -> Result<Value, Failure> {
    let read = browser
        .send("POST", &format!("{DASHBOARDS}/box-preview"), Some(body))
        .await?;
    Ok(ok(&read)?.clone())
}

#[tokio::test]
async fn cfg_03_a_ready_made_box_asks_only_what_it_needs_and_reads_only_the_answers() -> TestResult
{
    each_database("cfg_03_asked", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let ops = project(&mut ada, "OPS").await?;
        let next = release(&mut ada, &site.acme, "2.4").await?;
        let planned = issue_in(&site, &mut ada, &site.acme, "Planned in ACME").await?;
        ok(&plan_for(&mut ada, &planned, &next).await?)?;
        let other = issue_in(&site, &mut ada, &site.acme, "Not planned in ACME").await?;
        let in_ops = issue_in(&site, &mut ada, &ops, "In OPS").await?;
        let ops_release = release(&mut ada, &ops, "9.9").await?;
        let elsewhere = issue_in(&site, &mut ada, &ops, "Planned in OPS").await?;
        ok(&plan_for(&mut ada, &elsewhere, &ops_release).await?)?;

        // Without answers each box says what it asks and keeps the text of the list.
        let plain = ready_made(&mut ada, "").await?;
        for (entry, item) in READY_MADE_BOXES.iter().zip(&plain) {
            let asks = entry.asks.map(bb_core::dashboard::BoxAsks::code);
            assert_eq!(item["asks"].as_str(), asks, "{:?}", entry.which);
            assert_eq!(
                item["box"]["search_text"].as_str(),
                entry.text,
                "{:?}",
                entry.which
            );
        }

        // With a project and a release, the boxes that ask read only them; the others stay.
        let answered =
            ready_made(&mut ada, &format!("?project={}&release={next}", site.acme)).await?;
        for (entry, (before, after)) in READY_MADE_BOXES.iter().zip(plain.iter().zip(&answered)) {
            if entry.asks.is_none() {
                assert_eq!(before, after, "{:?}", entry.which);
            }
        }
        let progress = preview(&mut ada, body_of(&answered, ReadyMade::ProgressOfARelease)).await?;
        assert_eq!(progress["totals"]["all"]["issues"], 1, "{progress}");
        let changes = preview(
            &mut ada,
            body_of(&answered, ReadyMade::RecentChangesInThisProject),
        )
        .await?;
        assert_eq!(
            changed_issues(&changes),
            sorted(vec![planned, other]),
            "{changes}"
        );

        // A project alone answers *Recent changes*; *Progress of a release* keeps its stand-in.
        let project_only = ready_made(&mut ada, &format!("?project={ops}")).await?;
        let ops_changes = preview(
            &mut ada,
            body_of(&project_only, ReadyMade::RecentChangesInThisProject),
        )
        .await?;
        assert_eq!(
            changed_issues(&ops_changes),
            sorted(vec![in_ops, elsewhere]),
            "{ops_changes}"
        );
        assert_eq!(
            body_of(&project_only, ReadyMade::ProgressOfARelease),
            body_of(&plain, ReadyMade::ProgressOfARelease)
        );

        // A release without a project, a release not offered in the project, and a project the
        // person does not see are refused.
        for (query, status) in [
            (format!("?release={next}"), StatusCode::BAD_REQUEST),
            (
                format!("?project={ops}&release={next}"),
                StatusCode::NOT_FOUND,
            ),
            ("?project=NOPE".to_owned(), StatusCode::NOT_FOUND),
        ] {
            let refused = ada
                .send(
                    "GET",
                    &format!("{DASHBOARDS}/ready-made-boxes{query}"),
                    None,
                )
                .await?;
            assert_eq!(refused.status, status, "{query}: {}", refused.body);
        }
        let (mut bob, _) = site.person_in_acme(StartingRole::TeamMember, "bob").await?;
        let hidden = bob
            .send(
                "GET",
                &format!("{DASHBOARDS}/ready-made-boxes?project={ops}"),
                None,
            )
            .await?;
        assert_eq!(hidden.status, StatusCode::NOT_FOUND, "{}", hidden.body);
        Ok(())
    })
    .await
}
