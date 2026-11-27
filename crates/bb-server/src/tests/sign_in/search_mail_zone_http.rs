//! *E-mail me this search* after a change of *Region* over HTTP on SQLite and PostgreSQL (QRY-07,
//! ADR-0033, amendment 2026-11-24): when the next e-mail is due is worked out again in the new time
//! zone, so a person who moves east still gets the e-mail of that day.

use axum::Router;
use bb_app::context::Clock as _;
use bb_core::id::UserId;
use bb_testing::{Failure, TestDatabase, TestResult, each_database};
use jiff::Timestamp;
use serde_json::json;

use super::http::{ADA_EMAIL, Browser, Reply, rig_and_app};
use super::issues_site::{Site, ok};
use super::rig::Rig;
use super::search_mail_http::{EVERY_DAY, mails_to, pass_hours, save, set, start, stored};

#[tokio::test]
async fn qry_07_a_change_of_region_moves_the_next_e_mail_into_the_new_time_zone() -> TestResult {
    each_database("qry_07_region_moves", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let ada_id = site.org.admin.id;
        ok(&move_to(&mut ada, "Europe/Berlin").await?)?;
        // Monday 2027-03-22 at 3:00 in UTC: 4:00 in Berlin (UTC+1), 6:00 in Moscow (UTC+3).
        let monday: Timestamp = "2027-03-22T03:00:00Z".parse()?;
        rig.clock
            .advance(monday.as_second() - rig.clock.now().as_second());
        start(&rig).await?;
        let mut ada = Browser::signed_in_as(&app, ADA_EMAIL).await?;
        let search = save(&mut ada, "Open bugs", "").await?;
        ok(&set(&mut ada, &search, EVERY_DAY, false).await?)?;
        // Every day at 9:00 in Berlin: 8:00 in UTC.
        let in_berlin: Timestamp = "2027-03-22T08:00:00Z".parse()?;
        assert_eq!(stored(&rig, ada_id, &search).await?.next_at, in_berlin);
        // She moves to Moscow: 9:00 there is 6:00 in UTC, still to come today.
        ok(&move_to(&mut ada, "Europe/Moscow").await?)?;
        let in_moscow: Timestamp = "2027-03-22T06:00:00Z".parse()?;
        assert_eq!(stored(&rig, ada_id, &search).await?.next_at, in_moscow);
        // The e-mail of that day goes, once, at her new hour.
        pass_hours(&rig, 5).await?;
        assert_eq!(mails_to(&rig, ADA_EMAIL).len(), 1);
        // Taking her own zone away moves it again, to the zone of the organization.
        let mut ada = Browser::signed_in_as(&app, ADA_EMAIL).await?;
        let reset = ada
            .send("DELETE", "/api/v1/me/settings/region.time-zone", None)
            .await?;
        ok(&reset)?;
        let next = stored(&rig, ada_id, &search).await?.next_at;
        assert!(next > rig.clock.now(), "{next}");
        Ok(())
    })
    .await
}

/// Ada's e-mailed search of every day at 9:00 in Berlin, set on Monday 2027-03-22 at 3:00 in UTC;
/// her next e-mail is due at 8:00 in UTC. Ada's ID and the saved search.
async fn every_day_in_berlin(rig: &Rig, app: &Router) -> Result<(UserId, String), Failure> {
    let (site, mut ada) = Site::start(rig, app).await?;
    ok(&move_to(&mut ada, "Europe/Berlin").await?)?;
    let monday: Timestamp = "2027-03-22T03:00:00Z".parse()?;
    rig.clock
        .advance(monday.as_second() - rig.clock.now().as_second());
    start(rig).await?;
    let mut ada = Browser::signed_in_as(app, ADA_EMAIL).await?;
    let search = save(&mut ada, "Open bugs", "").await?;
    ok(&set(&mut ada, &search, EVERY_DAY, false).await?)?;
    let in_berlin: Timestamp = "2027-03-22T08:00:00Z".parse()?;
    let ada_id = site.org.admin.id;
    assert_eq!(stored(rig, ada_id, &search).await?.next_at, in_berlin);
    Ok((ada_id, search))
}

/// Sets the person's own time zone as `browser`.
async fn move_to(browser: &mut Browser, zone: &str) -> Result<Reply, Failure> {
    browser
        .send(
            "PUT",
            "/api/v1/me/settings/region.time-zone",
            Some(json!({"value": zone})),
        )
        .await
}

/// Ada's e-mail of 8:00 in UTC is due at 8:10, and no round queued it yet, when she moves to `zone`:
/// when her next e-mail is due right after the move, and how many e-mails came in the two hours
/// after it.
async fn moves_while_due(db: &TestDatabase, zone: &str) -> Result<(Timestamp, usize), Failure> {
    let (rig, app) = rig_and_app(db).await?;
    let (ada_id, search) = every_day_in_berlin(&rig, &app).await?;
    let inside: Timestamp = "2027-03-22T08:10:00Z".parse()?;
    rig.clock
        .advance(inside.as_second() - rig.clock.now().as_second());
    let mut ada = Browser::signed_in_as(&app, ADA_EMAIL).await?;
    ok(&move_to(&mut ada, zone).await?)?;
    let next = stored(&rig, ada_id, &search).await?.next_at;
    pass_hours(&rig, 2).await?;
    Ok((next, mails_to(&rig, ADA_EMAIL).len()))
}

#[tokio::test]
async fn qry_07_a_change_of_region_keeps_an_e_mail_that_is_due_already() -> TestResult {
    each_database("qry_07_region_keeps_due", async |db| {
        // Paris has the hour of Berlin: the e-mail of 8:00 in UTC stays due and goes.
        let due: Timestamp = "2027-03-22T08:00:00Z".parse()?;
        assert_eq!(moves_while_due(db, "Europe/Paris").await?, (due, 1));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn qry_07_a_move_west_while_the_e_mail_is_due_sends_it_at_the_new_hour() -> TestResult {
    each_database("qry_07_region_west_due", async |db| {
        // 9:00 in London is 9:00 in UTC, still to come that day: the e-mail goes then.
        let in_london: Timestamp = "2027-03-22T09:00:00Z".parse()?;
        assert_eq!(moves_while_due(db, "Europe/London").await?, (in_london, 1));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn qry_07_a_move_west_after_the_e_mail_of_the_day_waits_for_the_next_day() -> TestResult {
    each_database("qry_07_region_moves_west", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (ada_id, search) = every_day_in_berlin(&rig, &app).await?;
        // The e-mail of Monday goes at 9:00 in Berlin.
        pass_hours(&rig, 6).await?;
        assert_eq!(mails_to(&rig, ADA_EMAIL).len(), 1);
        // She moves to New York (UTC-4): 9:00 there is 13:00 in UTC, still Monday there, whose
        // e-mail went already. The next one is on Tuesday at 9:00 in New York.
        let mut ada = Browser::signed_in_as(&app, ADA_EMAIL).await?;
        ok(&move_to(&mut ada, "America/New_York").await?)?;
        let tuesday: Timestamp = "2027-03-23T13:00:00Z".parse()?;
        assert_eq!(stored(&rig, ada_id, &search).await?.next_at, tuesday);
        pass_hours(&rig, 12).await?;
        assert_eq!(mails_to(&rig, ADA_EMAIL).len(), 1);
        Ok(())
    })
    .await
}
