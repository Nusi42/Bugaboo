//! The e-mail of the exit demo of M10 (docs/milestones/M10/README.md, step 9): Ben's saved search
//! of the sample (`issues.work.views.mail` of `tools/dev/sample.json`) is e-mailed by the job at its
//! hour of his time zone, on its weekday, to him and nobody else, with the issues the search finds
//! for him and nothing of the sub-project he has *No access* on; a week later it goes again, also
//! when nothing changed. The screens of step 9 are `web/app/e2e/m10-exit-demo.spec.ts`, which read
//! the e-mail from the test mailbox of the run.

use bb_app::context::Clock as _;
use bb_dev_words::sample::Layout;

use super::super::plan_site::change;
use super::super::views_site::issue_in;
use super::*;

/// Ben's time zone in the demo.
const BENS_ZONE: &str = "Europe/Berlin";
/// Sunday 2027-01-17 at noon in UTC, the day before his weekday.
const SUNDAY_NOON: &str = "2027-01-17T12:00:00Z";
/// Monday 2027-01-18 at 8:00 in Berlin (UTC+1 in winter): the hour of the plan.
const MONDAY_AT_HIS_HOUR: &str = "2027-01-18T07:00:00Z";
/// The whole hours from Sunday noon to the hour before his hour.
const HOURS_BEFORE: i64 = 18;
/// The hours from then to the end of his hour: the e-mail goes at its own place in that hour.
const THROUGH_HIS_HOUR: i64 = 2;
/// The hours of a week.
const WEEK_HOURS: i64 = 24 * 7;

/// Makes an issue of the project (by ID) assigned to `person`, as Ada: its readable ID.
async fn assigned(
    ada: &mut Browser,
    (project, kind): (&str, &str),
    title: &str,
    person: UserId,
) -> Result<String, Failure> {
    issue_in(
        ada,
        (project, kind),
        title,
        json!({"assigned_to": [person.to_string()]}),
    )
    .await
}

#[tokio::test]
async fn m10_exit_demo_9_bens_weekly_search_goes_at_its_hour_with_only_what_he_may_see()
-> TestResult {
    each_database("m10_exit_demo_9_weekly_search", async |db| {
        let views = Layout::bundled()?.issues.work.views;
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (mut ben, ben_id) = site
            .person_called(StartingRole::TeamMember, "ben", &views.colleague)
            .await?;
        let ben_email = "ben@example.test";
        let hidden_place = ok(&ada
            .send(
                "POST",
                &format!("/api/v1/projects/{}/sub-projects", site.acme),
                Some(json!({"short_name": views.hidden_place, "name": views.hidden_place})),
            )
            .await?)?["id"]
            .as_str()
            .ok_or("a sub-project without ID")?
            .to_owned();
        // His open work, his finished work, an issue of somebody else and one of his on the
        // sub-project he then gets *No access* on.
        let acme = (site.acme.as_str(), site.kind.as_str());
        let open = assigned(&mut ada, acme, "Fix the sign-in page", ben_id).await?;
        let finished = assigned(&mut ada, acme, "Write the old notes", ben_id).await?;
        ok(&change(&mut ada, &finished, json!({"status": "done"})).await?)?;
        let not_his = key_of(&site.create(&mut ada, "Somebody else's work").await?)?;
        let hidden = assigned(
            &mut ada,
            (&hidden_place, &site.kind),
            "Ask for the storage permission",
            ben_id,
        )
        .await?;
        ok(&ada
            .send(
                "POST",
                &format!("/api/v1/projects/{hidden_place}/assignments"),
                Some(json!({"who": {"person": ben_id}, "applies_to": "project-and-sub-projects"})),
            )
            .await?)?;
        ok(&ben
            .send(
                "PUT",
                "/api/v1/me/settings/region.time-zone",
                Some(json!({"value": BENS_ZONE})),
            )
            .await?)?;
        let sunday: Timestamp = SUNDAY_NOON.parse()?;
        rig.clock
            .advance(sunday.as_second() - rig.clock.now().as_second());
        start(&rig).await?;
        // *E-mail me this search* on his saved search: every Monday at 8:00, also when nothing
        // changed.
        let mut ben = Browser::signed_in_as(&app, ben_email).await?;
        let search = save(&mut ben, &views.mail.name, &views.mail.text).await?;
        ok(&set_at(&mut ben, &search, (views.mail.days, views.mail.hour), false).await?)?;
        let monday: Timestamp = MONDAY_AT_HIS_HOUR.parse()?;
        assert_eq!(stored(&rig, ben_id, &search).await?.next_at, monday);
        // Nothing goes before his hour.
        pass_hours(&rig, HOURS_BEFORE).await?;
        assert!(mails_to(&rig, ben_email).is_empty());
        // In his hour one e-mail goes, to him and to nobody else.
        pass_hours(&rig, THROUGH_HIS_HOUR).await?;
        let sent: Vec<_> = rig
            .mailer
            .messages()
            .into_iter()
            .filter(is_search_mail)
            .collect();
        assert_eq!(sent.len(), 1, "{sent:?}");
        let mail = &sent[0];
        assert_eq!(mail.to, ben_email);
        assert!(mail.subject.contains(&views.mail.name), "{}", mail.subject);
        // With his open work, and without what the search does not find or he may not see.
        assert!(
            mail.text.contains(&format!("/issues/{open}")),
            "{}",
            mail.text
        );
        for left_out in [&finished, &not_his, &hidden] {
            assert!(
                !mail.text.contains(left_out.as_str()),
                "{left_out}: {}",
                mail.text
            );
        }
        assert!(!mail.text.contains("storage permission"), "{}", mail.text);
        // A week later it goes again, though nothing changed.
        pass_hours(&rig, WEEK_HOURS).await?;
        assert_eq!(mails_to(&rig, ben_email).len(), 2);
        Ok(())
    })
    .await
}
