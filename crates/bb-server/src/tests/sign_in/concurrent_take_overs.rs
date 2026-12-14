//! Ten Project leads take one page over (*Edit anyway*) at the same moment, again and again, on
//! four threads: the take-overs wait for each other at the row of the lock, so none ends in an
//! error of the server, a refusal is one of the known ones, and one of them holds the page at the
//! end (ADR-0019).

use bb_app::access::StartingRole;
use bb_testing::{Failure, TestResult, each_database};
use tokio::task::JoinSet;

use super::super::http::rig_and_app;
use super::super::issues_site::Site;
use super::{PEOPLE, REFUSED, ROUNDS, edit_anyway, page, take, writer, writers};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn doc_07_ten_take_overs_of_one_page_at_once_leave_one_holder() -> TestResult {
    each_database("doc_07_ten_take_overs", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let first = page(&mut ada, &acme, "Release checklist", None).await?;
        let people = writers(&site, (StartingRole::ProjectLead, "taker")).await?;
        let ids: Vec<String> = people.iter().map(|writer| writer.id.clone()).collect();
        // Somebody edits the page, and the ten take it over at the same moment, each a few times.
        let mut holder = writer(&site, StartingRole::TeamMember, "holder", PEOPLE).await?;
        take(&mut holder, &first).await?.ok_or("the page is free")?;
        let mut taking = JoinSet::new();
        for mut writer in people {
            let record = first.record.clone();
            taking.spawn(async move {
                // Each takes it over again and again, so the ten keep meeting at the lock row.
                let mut replies = Vec::new();
                for _ in 0..ROUNDS {
                    replies.push(edit_anyway(&mut writer, &record).await?);
                }
                Ok::<_, Failure>(replies)
            });
        }
        while let Some(done) = taking.join_next().await {
            for reply in done?? {
                assert!(!reply.status.is_server_error(), "{}", reply.body);
                if !reply.status.is_success() {
                    assert!(REFUSED.contains(&reply.code()), "{}", reply.body);
                }
            }
        }
        // One lock is left, and one of the ten holds it.
        let locks = rig.database.edit_lock_rows().await?;
        assert_eq!(locks.len(), 1, "{locks:#?}");
        assert!(ids.contains(&locks[0].holder.to_string()), "{locks:#?}");
        Ok(())
    })
    .await
}
