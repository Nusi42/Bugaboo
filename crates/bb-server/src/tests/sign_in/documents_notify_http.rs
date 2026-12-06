//! Mentions in pages and following documents over HTTP on SQLite and PostgreSQL (ISS-05, ISS-07;
//! ADR-0033, amendment 2026-12-04): a mention tells the person once and only if they may see the
//! page, and a follower hears of each new version, rename and move.

use axum::http::StatusCode;
use bb_app::access::StartingRole;
use bb_testing::{Failure, TestResult, each_database};
use serde_json::json;

use super::document_links_http::{page_with, save_as_ada};
use super::documents_http::{change, documents, get};
use super::http::{Browser, rig_and_app};
use super::issues_site::{Site, ok, text_in};
use super::policy_rig::Member;
use super::removal_http::{remove, switch_off};

/// The notifications of `browser` about documents: what happened and the name of the document.
async fn document_news(browser: &mut Browser) -> Result<Vec<(String, String)>, Failure> {
    let listed = browser
        .send("GET", "/api/v1/notifications?limit=50", None)
        .await?;
    Ok(ok(&listed)?["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            Some((
                item["document_news"].as_str()?.to_owned(),
                item["document"]["name"].as_str()?.to_owned(),
            ))
        })
        .collect())
}

#[tokio::test]
async fn iss_05_a_mention_in_a_page_tells_the_person_once_if_they_may_see_the_page() -> TestResult {
    each_database("iss_05_page_mentions", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let (mut bea, _) = site
            .person_called(StartingRole::TeamMember, "bea", "Bea Reader")
            .await?;
        // A guest sees no documents: a mention of them names nobody.
        let (mut gus, _) = site
            .person_called(StartingRole::Guest, "gus", "Gus Outside")
            .await?;
        let page = page_with(
            &mut ada,
            &acme,
            "Plan",
            "@bea.reader and @gus.outside, please read.",
        )
        .await?;
        assert_eq!(
            document_news(&mut bea).await?,
            vec![("mentioned".to_owned(), "Plan".to_owned())]
        );
        save_as_ada(&mut ada, &acme, &page, "@bea.reader, please read it again.").await?;
        assert_eq!(document_news(&mut bea).await?.len(), 1, "told once");
        assert_eq!(document_news(&mut gus).await?, Vec::new());
        // A mention taken out and written again is a new mention.
        save_as_ada(&mut ada, &acme, &page, "Nobody.").await?;
        save_as_ada(&mut ada, &acme, &page, "@bea.reader, back again.").await?;
        assert_eq!(document_news(&mut bea).await?.len(), 2);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn iss_07_a_follower_of_a_document_hears_of_a_new_version_batched() -> TestResult {
    each_database("iss_07_document_follow", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let page = page_with(&mut ada, &acme, "Runbook", "First.").await?;
        let id = text_in(&page, "id")?;
        assert_eq!(page["following"], json!(true), "the maker follows the page");
        let (mut tom, _) = site.person_in_acme(StartingRole::TeamMember, "tom").await?;
        let follow = format!("{}/{id}/follow", documents(&acme));
        let done = tom.send("PUT", &follow, None).await?;
        assert_eq!(done.status, StatusCode::NO_CONTENT, "{}", done.body);
        assert_eq!(
            ok(&get(&mut tom, &acme, &id).await?)?["following"],
            json!(true)
        );
        save_as_ada(&mut ada, &acme, &page, "Second.").await?;
        let renamed = ok(&get(&mut ada, &acme, &id).await?)?["version"].clone();
        ok(&change(
            &mut ada,
            &acme,
            &id,
            json!({"version": renamed, "name": "Run book"}),
        )
        .await?)?;
        let mut heard = document_news(&mut tom).await?;
        heard.sort();
        assert_eq!(
            heard,
            vec![
                ("new-version".to_owned(), "Run book".to_owned()),
                ("renamed".to_owned(), "Run book".to_owned()),
            ]
        );
        // Ada hears of nothing she did herself.
        assert_eq!(document_news(&mut ada).await?, Vec::new());
        let stop = tom.send("DELETE", &follow, None).await?;
        assert_eq!(stop.status, StatusCode::NO_CONTENT, "{}", stop.body);
        save_as_ada(&mut ada, &acme, &page, "Third.").await?;
        assert_eq!(document_news(&mut tom).await?.len(), 2);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn priv_04_removal_ends_the_follows_of_documents_of_the_removed_person_only() -> TestResult {
    each_database("priv_04_document_follows_removed", async |db| {
        use bb_app::documents::DocumentLinkStore as _;

        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let page = page_with(&mut ada, &site.acme, "Runbook", "First.").await?;
        let follow = format!("{}/{}/follow", documents(&site.acme), text_in(&page, "id")?);
        let (mut bob, bob_id) = site.person(StartingRole::TeamMember, "bob").await?;
        let (mut tom, tom_id) = site
            .person_called(StartingRole::TeamMember, "tom", "Tom Reader")
            .await?;
        for browser in [&mut bob, &mut tom] {
            let done = browser.send("PUT", &follow, None).await?;
            assert_eq!(done.status, StatusCode::NO_CONTENT, "{}", done.body);
        }
        switch_off(&mut ada, bob_id).await?;
        let removed = remove(&mut ada, bob_id, json!({"comments": "keep"})).await?;
        assert_eq!(removed["status"], 204, "{removed}");
        rig.run_jobs().await?;
        let document = text_in(&page, "record_id")?
            .parse()
            .map_err(|_| "a document ID")?;
        let followers: Vec<_> = rig
            .storage
            .document_followers(document)
            .await?
            .into_iter()
            .map(|follower| follower.person)
            .collect();
        assert!(!followers.contains(&bob_id), "{followers:?}");
        assert!(followers.contains(&tom_id), "{followers:?}");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn iss_07_the_news_of_one_document_goes_in_one_e_mail_and_of_another_in_its_own() -> TestResult
{
    each_database("iss_07_document_mail_batch", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        rig.turn_mail_on().await?;
        rig.set_organization_switch("notifications.followed-activity-by-mail", true)
            .await?;
        let runbook = page_with(&mut ada, &site.acme, "Runbook", "First.").await?;
        let plan = page_with(&mut ada, &site.acme, "Plan", "First.").await?;
        let (mut tom, _) = site.person_in_acme(StartingRole::TeamMember, "tom").await?;
        for page in [&runbook, &plan] {
            let follow = format!("{}/{}/follow", documents(&site.acme), text_in(page, "id")?);
            let done = tom.send("PUT", &follow, None).await?;
            assert_eq!(done.status, StatusCode::NO_CONTENT, "{}", done.body);
        }
        rig.clock.advance(5);
        // Two changes of one page, and one of another.
        save_as_ada(&mut ada, &site.acme, &runbook, "Second.").await?;
        save_as_ada(&mut ada, &site.acme, &runbook, "Third.").await?;
        save_as_ada(&mut ada, &site.acme, &plan, "Second.").await?;
        assert_eq!(document_news(&mut tom).await?.len(), 3);
        rig.clock
            .advance(bb_core::notification::MAIL_BATCH_SECONDS + 1);
        rig.run_jobs().await?;
        let mails: Vec<_> = rig
            .mailer
            .messages()
            .into_iter()
            .filter(|mail| mail.to == "tom@example.test")
            .collect();
        assert_eq!(mails.len(), 2, "one e-mail for each document");
        let runbook_mail = mails
            .iter()
            .find(|mail| mail.text.contains("Runbook"))
            .ok_or("an e-mail of the runbook")?;
        assert_eq!(
            runbook_mail.text.matches("Runbook").count(),
            2,
            "{}",
            runbook_mail.text
        );
        assert!(!runbook_mail.text.contains("Plan"), "{}", runbook_mail.text);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn iss_07_a_follower_who_may_not_see_the_document_any_more_is_dropped() -> TestResult {
    each_database("iss_07_document_follower_dropped", async |db| {
        use bb_app::documents::DocumentLinkStore as _;

        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let page = page_with(&mut ada, &site.acme, "Runbook", "First.").await?;
        let follow = format!("{}/{}/follow", documents(&site.acme), text_in(&page, "id")?);
        // Tom is a team member everywhere; then he is given no access to ACME.
        let (mut tom, id) = site.person(StartingRole::TeamMember, "tom").await?;
        let done = tom.send("PUT", &follow, None).await?;
        assert_eq!(done.status, StatusCode::NO_CONTENT, "{}", done.body);
        let acme = site.acme.parse().map_err(|_| "a project ID")?;
        let holder = Member {
            id,
            session: String::new(),
        };
        site.org.forbid(&holder, acme).await?;
        rig.clock.advance(5);
        save_as_ada(&mut ada, &site.acme, &page, "Second.").await?;
        // Reading notifications catches the reader of the outbox up.
        assert_eq!(document_news(&mut ada).await?, Vec::new());
        let document = text_in(&page, "record_id")?
            .parse()
            .map_err(|_| "a document ID")?;
        let followers: Vec<_> = rig
            .storage
            .document_followers(document)
            .await?
            .into_iter()
            .map(|follower| follower.person)
            .collect();
        assert!(!followers.contains(&holder.id), "{followers:?}");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn iss_07_the_author_of_document_news_is_shown_as_the_reader_sees_people_in_its_project()
-> TestResult {
    each_database("iss_07_document_news_author", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let page = page_with(&mut ada, &site.acme, "Runbook", "First.").await?;
        // Tom has a role in ACME only: in the organization he sees nobody's name.
        let (mut tom, _) = site.person_in_acme(StartingRole::TeamMember, "tom").await?;
        let follow = format!("{}/{}/follow", documents(&site.acme), text_in(&page, "id")?);
        let done = tom.send("PUT", &follow, None).await?;
        assert_eq!(done.status, StatusCode::NO_CONTENT, "{}", done.body);
        rig.clock.advance(5);
        save_as_ada(&mut ada, &site.acme, &page, "Second.").await?;
        let listed = tom
            .send("GET", "/api/v1/notifications?limit=50", None)
            .await?;
        let items = ok(&listed)?["items"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let news = items
            .iter()
            .find(|item| item["document_news"] == "new-version")
            .ok_or("the news of the new version")?;
        assert!(news["by"]["name"].is_string(), "{news}");
        Ok(())
    })
    .await
}
