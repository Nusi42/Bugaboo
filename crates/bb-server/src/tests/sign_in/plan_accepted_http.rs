//! *Keep and accept* by the cause of a warning over HTTP (PLAN-13, ADR-0043, amendment M11): a
//! *Delay* after an issue it waits for and a *Delay* after the date of its release are two causes,
//! so accepting one fades only that one. Every flow runs on SQLite and PostgreSQL.

use bb_testing::{TestResult, each_database};
use serde_json::{Value, json};

use super::http::rig_and_app;
use super::issues_site::{Site, ok};
use super::plan_site::{
    MONDAY, TIMELINE, ask, blocks, change, id_of_key, issue, overlapping, page, release,
    warnings_on,
};

/// The warning of this cause in a list of warnings of one issue.
fn of_cause<'a>(warnings: &[&'a Value], cause: &str) -> Option<&'a Value> {
    warnings
        .iter()
        .copied()
        .find(|warning| warning["cause"] == cause)
}

#[tokio::test]
async fn plan_13_accepting_a_delay_after_a_release_keeps_the_delay_after_an_issue() -> TestResult {
    each_database("plan_13_accepted_cause", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (first, then) = overlapping(&site, &mut ada).await?;
        blocks(&mut ada, &first, &then).await?;
        // *Login screen* ends on Friday, a day after the release date of 2.5.
        let next = release(&site, &mut ada, "2.5", "2027-03-04").await?;
        ok(&change(&mut ada, &then, json!({"planned_for_release": next})).await?)?;
        let then_id = id_of_key(&mut ada, &then).await?;
        let body = ask(&site, MONDAY, "2027-03-31", json!({}));
        let before = page(&mut ada, body.clone()).await?;
        let warnings = warnings_on(&before, &then_id);
        let after_issue = of_cause(&warnings, "dependency").ok_or("no delay after an issue")?;
        let after_release = of_cause(&warnings, "release").ok_or("no delay after a release")?;
        assert_eq!(after_issue["kind"], "delay");
        assert_eq!(after_release["kind"], "delay");
        let version = issue(&mut ada, &then).await?["version"].clone();
        let accepted = ada
            .send(
                "POST",
                &format!("{TIMELINE}/accepted-warnings"),
                Some(json!({
                    "issue": then,
                    "version": version,
                    "kind": "delay",
                    "cause": "release",
                    "timeline": {"zoom": "week"},
                })),
            )
            .await?;
        assert_eq!(ok(&accepted)?["causes"], json!(["release"]));
        // Only the delay after the release is faded; the delay after the issue stays open.
        let after = page(&mut ada, body).await?;
        let warnings = warnings_on(&after, &then_id);
        let after_release = of_cause(&warnings, "release").ok_or("no delay after a release")?;
        let after_issue = of_cause(&warnings, "dependency").ok_or("no delay after an issue")?;
        assert!(after_release["accepted"].is_object(), "{after}");
        assert_eq!(after_issue["accepted"], Value::Null, "{after}");
        // A cause the issue does not have is refused like a kind it does not have.
        let version = issue(&mut ada, &then).await?["version"].clone();
        let wrong = ada
            .send(
                "POST",
                &format!("{TIMELINE}/accepted-warnings"),
                Some(json!({
                    "issue": then,
                    "version": version,
                    "kind": "delay",
                    "cause": "sub-issue",
                    "timeline": {"zoom": "week"},
                })),
            )
            .await?;
        assert_eq!(wrong.code(), "request.invalid", "{}", wrong.body);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn plan_13_accepting_a_delay_without_a_cause_keeps_every_cause_it_has() -> TestResult {
    each_database("plan_13_accepted_every_cause", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (first, then) = overlapping(&site, &mut ada).await?;
        blocks(&mut ada, &first, &then).await?;
        let next = release(&site, &mut ada, "2.5", "2027-03-04").await?;
        ok(&change(&mut ada, &then, json!({"planned_for_release": next})).await?)?;
        let then_id = id_of_key(&mut ada, &then).await?;
        let body = ask(&site, MONDAY, "2027-03-31", json!({}));
        let version = issue(&mut ada, &then).await?["version"].clone();
        // A client that names no cause, as before causes were kept: every *Delay* the issue has.
        let accepted = ada
            .send(
                "POST",
                &format!("{TIMELINE}/accepted-warnings"),
                Some(json!({
                    "issue": then,
                    "version": version,
                    "kind": "delay",
                    "timeline": {"zoom": "week"},
                })),
            )
            .await?;
        assert_eq!(ok(&accepted)?["causes"], json!(["dependency", "release"]));
        let after = page(&mut ada, body).await?;
        let warnings = warnings_on(&after, &then_id);
        for cause in ["dependency", "release"] {
            let faded = of_cause(&warnings, cause).ok_or("no delay of this cause")?;
            assert!(faded["accepted"].is_object(), "{cause}: {after}");
        }
        Ok(())
    })
    .await
}
