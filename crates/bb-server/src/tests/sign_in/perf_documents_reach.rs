//! The lists of pins of documents and of *Recently opened* on SQLite and PostgreSQL (PERF-N1, CFG-05, CFG-03): the
//! documents, the folders and the issues they name are read together and judged by the one rule of sight of each, so a
//! longer list runs as many statements as a short one.

use bb_core::pin::PINS_MAX;
use bb_core::recently_opened::RECENTLY_OPENED_MOST;
use bb_testing::{Failure, TestResult, each_database};
use serde_json::{Value, json};

use super::documents_http::created;
use super::documents_restricted_http::restricted;
use super::http::{Browser, Reply, rig_and_app};
use super::issues_site::{Site, key_in, ok, text_in};
use super::perf_queries::{Counter, assert_as_many_statements};

const PINS: &str = "/api/v1/me/pins";
const OPENED: &str = "/api/v1/me/recently-opened";

/// The most statements the list of pins of documents runs.
const PINS_AT_MOST: usize = 40;

/// The most statements the list of recently opened runs.
const OPENED_AT_MOST: usize = 40;

/// The answer of a change, which has to be a success without a body.
fn done(reply: Reply) -> Result<(), Failure> {
    assert!(reply.status.is_success(), "{}", reply.body);
    Ok(())
}

/// The statements one read of `path` runs after a read that warms the caches, and how many items it answered.
async fn statements_of(
    browser: &mut Browser,
    counter: &mut Counter<'_>,
    path: &str,
) -> Result<(usize, usize), Failure> {
    ok(&browser.send("GET", path, None).await?)?;
    counter.take();
    let reply = browser.send("GET", path, None).await?;
    let items = ok(&reply)?["items"].as_array().map_or(0, Vec::len);
    Ok((counter.take(), items))
}

#[tokio::test]
async fn perf_n1_thirty_pins_of_documents_run_as_many_statements_as_five() -> TestResult {
    each_database("perf_n1_pins_documents", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let mut made: Vec<(&str, String)> = Vec::new();
        for number in 0..PINS_MAX {
            // Pages, folders (every third one restricted to a group Ada is in) and, in the folders, no more.
            let (kind, name) = if number % 3 == 0 {
                ("folder", format!("Folder {number}"))
            } else {
                ("page", format!("Page {number}"))
            };
            let id = text_in(&created(&mut ada, acme, kind, &name, None).await?, "id")?;
            if number % 6 == 0 {
                restricted(&mut ada, acme, &id, &[design]).await?;
            }
            made.push((kind, id));
        }
        let pin = |kind: &str, id: &str| json!({"kind": kind, "target": id, "project": acme});
        let mut counter = Counter::on(&rig.database);
        for (kind, id) in &made[..5] {
            done(ada.send("POST", PINS, Some(pin(kind, id))).await?)?;
        }
        let (on_five, five) = statements_of(&mut ada, &mut counter, PINS).await?;
        for (kind, id) in &made[5..] {
            done(ada.send("POST", PINS, Some(pin(kind, id))).await?)?;
        }
        let (on_thirty, thirty) = statements_of(&mut ada, &mut counter, PINS).await?;
        assert_eq!((five, thirty), (5, PINS_MAX));
        assert_as_many_statements(on_five, on_thirty, PINS_AT_MOST, "a longer list of pins");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn perf_n1_ten_things_recently_opened_run_as_many_statements_as_five() -> TestResult {
    each_database("perf_n1_recently_opened", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let mut opens: Vec<Value> = Vec::new();
        for number in 0..RECENTLY_OPENED_MOST {
            if number % 2 == 0 {
                let key = key_in(ok(&site
                    .create(&mut ada, &format!("Issue {number}"))
                    .await?)?)?;
                opens.push(json!({"kind": "issue", "target": key}));
            } else {
                let page = text_in(
                    &created(&mut ada, acme, "page", &format!("Page {number}"), None).await?,
                    "id",
                )?;
                opens.push(json!({"kind": "document", "target": page, "project": acme}));
            }
        }
        let mut counter = Counter::on(&rig.database);
        for body in &opens[..5] {
            rig.clock.advance(1);
            done(ada.send("PUT", OPENED, Some(body.clone())).await?)?;
        }
        let (on_five, five) = statements_of(&mut ada, &mut counter, OPENED).await?;
        for body in &opens[5..] {
            rig.clock.advance(1);
            done(ada.send("PUT", OPENED, Some(body.clone())).await?)?;
        }
        let (on_ten, ten) = statements_of(&mut ada, &mut counter, OPENED).await?;
        assert_eq!((five, ten), (5, RECENTLY_OPENED_MOST));
        assert_as_many_statements(on_five, on_ten, OPENED_AT_MOST, "a longer list");
        Ok(())
    })
    .await
}
