//! The lists of a person's pins and e-mailed searches on SQLite and PostgreSQL (PERF-05, PERF-N1,
//! CFG-05, QRY-07): each reads its saved searches at once, with their columns and shares, so a
//! longer list runs as many statements as a short one. Some of the searches are the person's own and
//! some are shared with them.

use bb_app::access::StartingRole;
use bb_core::pin::PINS_MAX;
use bb_core::search_mail::SEARCH_MAILS_MAX;
use bb_testing::{Failure, TestResult, each_database};
use serde_json::json;

use super::http::Reply;
use super::http::{Browser, rig_and_app};
use super::issues_site::{Site, ok};
use super::perf_queries::{Counter, assert_as_many_statements};
use super::search_mail_http::{EVERY_DAY, MAILS, save, set};

const PINS: &str = "/api/v1/me/pins";

/// The most statements the list of e-mailed searches runs.
const MAILS_AT_MOST: usize = 38;

/// The most statements the list of pins runs.
const PINS_AT_MOST: usize = 37;

/// `count` saved searches of Ada's, every other one made by Bob and shared with the project, so
/// Ada reaches it by the share: their IDs.
async fn searches(
    site: &Site<'_>,
    (ada, bob): (&mut Browser, &mut Browser),
    count: usize,
) -> Result<Vec<String>, Failure> {
    let mut made = Vec::with_capacity(count);
    for number in 0..count {
        let name = format!("Search {number}");
        let id = if number % 2 == 0 {
            save(ada, &name, "").await?
        } else {
            let id = save(bob, &name, "").await?;
            ok(&bob
                .send(
                    "POST",
                    &format!("/api/v1/saved-searches/{id}/shares"),
                    Some(json!({"kind": "project", "id": site.acme})),
                )
                .await?)?;
            id
        };
        made.push(id);
    }
    Ok(made)
}

/// Pins `target` of `kind` as `browser`.
async fn pin(browser: &mut Browser, kind: &str, target: &str) -> Result<(), Failure> {
    let reply: Reply = browser
        .send("POST", PINS, Some(json!({"kind": kind, "target": target})))
        .await?;
    assert!(reply.status.is_success(), "{}", reply.body);
    Ok(())
}

/// The statements one read of `path` runs, after a read that warms the caches, and how many items
/// of `list` it answered.
async fn statements_of(
    browser: &mut Browser,
    counter: &mut Counter<'_>,
    (path, list): (&str, &str),
) -> Result<(usize, usize), Failure> {
    ok(&browser.send("GET", path, None).await?)?;
    counter.take();
    let reply = browser.send("GET", path, None).await?;
    let items = ok(&reply)?[list].as_array().map_or(0, Vec::len);
    Ok((counter.take(), items))
}

#[tokio::test]
async fn perf_05_the_list_of_e_mailed_searches_runs_as_many_statements_for_twenty_as_for_five()
-> TestResult {
    each_database("perf_05_search_mails_list", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (mut bob, _) = site
            .person_called(StartingRole::TeamMember, "bob", "Bob Baker")
            .await?;
        let made = searches(&site, (&mut ada, &mut bob), SEARCH_MAILS_MAX).await?;
        let mut counter = Counter::on(&rig.database);
        for search in &made[..5] {
            ok(&set(&mut ada, search, EVERY_DAY, false).await?)?;
        }
        let (on_five, five) =
            statements_of(&mut ada, &mut counter, (MAILS, "search_mails")).await?;
        for search in &made[5..] {
            ok(&set(&mut ada, search, EVERY_DAY, false).await?)?;
        }
        let (on_twenty, twenty) =
            statements_of(&mut ada, &mut counter, (MAILS, "search_mails")).await?;
        assert_eq!((five, twenty), (5, SEARCH_MAILS_MAX));
        assert_as_many_statements(on_five, on_twenty, MAILS_AT_MOST, "a longer list");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn perf_05_a_page_of_thirty_pins_runs_as_many_statements_as_a_page_of_five() -> TestResult {
    each_database("perf_05_pins_page", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (mut bob, _) = site
            .person_called(StartingRole::TeamMember, "bob", "Bob Baker")
            .await?;
        // A project and saved searches, up to the most pins a person has.
        let made = searches(&site, (&mut ada, &mut bob), PINS_MAX - 1).await?;
        pin(&mut ada, "project", &site.acme).await?;
        let mut counter = Counter::on(&rig.database);
        for search in &made[..4] {
            pin(&mut ada, "saved-search", search).await?;
        }
        let (on_five, five) = statements_of(&mut ada, &mut counter, (PINS, "items")).await?;
        for search in &made[4..] {
            pin(&mut ada, "saved-search", search).await?;
        }
        let (on_thirty, thirty) = statements_of(&mut ada, &mut counter, (PINS, "items")).await?;
        assert_eq!((five, thirty), (5, PINS_MAX));
        assert_as_many_statements(on_five, on_thirty, PINS_AT_MOST, "a longer list");
        Ok(())
    })
    .await
}
