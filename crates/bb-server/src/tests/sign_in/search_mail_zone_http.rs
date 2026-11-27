//! *E-mail me this search* after a change of *Region* over HTTP on SQLite and PostgreSQL (QRY-07,
//! ADR-0033, amendment 2026-11-24): when the next e-mail is due is worked out again in the new time
//! zone, so a person who moves east still gets the e-mail of that day.

use bb_app::context::Clock as _;
use bb_testing::{TestResult, each_database};
use jiff::Timestamp;
use serde_json::json;

use super::http::{ADA_EMAIL, Browser, rig_and_app};
use super::issues_site::{Site, ok};
use super::search_mail_http::{EVERY_DAY, mails_to, pass_hours, save, set, start, stored};

#[tokio::test]
async fn qry_07_a_change_of_region_moves_the_next_e_mail_into_the_new_time_zone() -> TestResult {
    each_database("qry_07_region_moves", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let ada_id = site.org.admin.id;
        let zone = |name: &str| json!({"value": name});
        ok(&ada
            .send(
                "PUT",
                "/api/v1/me/settings/region.time-zone",
                Some(zone("Europe/Berlin")),
            )
            .await?)?;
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
        ok(&ada
            .send(
                "PUT",
                "/api/v1/me/settings/region.time-zone",
                Some(zone("Europe/Moscow")),
            )
            .await?)?;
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
