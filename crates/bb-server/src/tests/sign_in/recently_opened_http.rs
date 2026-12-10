//! *Recently opened* over HTTP on SQLite and PostgreSQL (CFG-03, ADR-0050, decision 6): the person's
//! own last ten issues and documents, the newest first, each shown only while they see it, recorded
//! by the screen and never by a read, and deleted with the person.

use axum::http::StatusCode;
use bb_app::access::StartingRole;
use bb_app::ports::PersonData as _;
use bb_core::recently_opened::RECENTLY_OPENED_MOST;
use bb_testing::{Failure, TestResult, each_database};
use serde_json::{Value, json};

use super::access_keys_http::a_key_is_turned_away_first;
use super::documents_http::{created, documents};
use super::documents_restricted_http::restricted;
use super::http::{Browser, Reply, rig_and_app};
use super::issues_site::{Site, key_in, ok, text_in};
use super::removal_http::{remove, switch_off};
use super::rig::Rig;

const OPENED: &str = "/api/v1/me/recently-opened";

/// Says that `browser` opened an issue or a document; the answer.
async fn open(
    rig: &Rig,
    browser: &mut Browser,
    kind: &str,
    target: &str,
    project: Option<&str>,
) -> Result<Reply, Failure> {
    // The clock stands still between requests; each open is a moment of its own.
    rig.clock.advance(1);
    let mut body = json!({"kind": kind, "target": target});
    if let Some(project) = project {
        body["project"] = json!(project);
    }
    browser.send("PUT", OPENED, Some(body)).await
}

/// What `browser` sees listed, as `(kind, name)` newest first.
async fn listed(browser: &mut Browser) -> Result<Vec<(String, String)>, Failure> {
    let list = browser.send("GET", OPENED, None).await?;
    Ok(ok(&list)?["items"]
        .as_array()
        .ok_or("no items")?
        .iter()
        .map(|item: &Value| {
            (
                item["kind"].as_str().unwrap_or_default().to_owned(),
                item["name"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect())
}

fn pair(kind: &str, name: &str) -> (String, String) {
    (kind.to_owned(), name.to_owned())
}

#[tokio::test]
async fn cfg_03_what_the_person_opened_is_listed_newest_first_and_only_once() -> TestResult {
    each_database("cfg_03_opened_list", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let first = key_in(ok(&site.create(&mut ada, "First").await?)?)?;
        let second = key_in(ok(&site.create(&mut ada, "Second").await?)?)?;
        let page = text_in(
            &created(&mut ada, acme, "page", "Runbook", None).await?,
            "id",
        )?;
        assert!(listed(&mut ada).await?.is_empty());
        for (kind, target, project) in [
            ("issue", first.as_str(), None),
            ("issue", second.as_str(), None),
            ("document", page.as_str(), Some(acme.as_str())),
            ("issue", first.as_str(), None),
        ] {
            let done = open(&rig, &mut ada, kind, target, project).await?;
            assert_eq!(done.status, StatusCode::NO_CONTENT, "{}", done.body);
        }
        // Opening again moves a thing to the front; it is listed once.
        assert_eq!(
            listed(&mut ada).await?,
            [
                pair("issue", "First"),
                pair("document", "Runbook"),
                pair("issue", "Second")
            ]
        );
        let list = ok(&ada.send("GET", OPENED, None).await?)?.clone();
        assert_eq!(list["items"][0]["id"], json!(first));
        assert_eq!(list["items"][1]["id"], json!(page));
        // The list is the person's own.
        let (mut bob, _) = site.person_in_acme(StartingRole::TeamMember, "bob").await?;
        assert!(listed(&mut bob).await?.is_empty());
        // Reading an issue or a document records nothing.
        ok(&bob
            .send("GET", &format!("/api/v1/issues/{first}"), None)
            .await?)?;
        assert!(listed(&mut bob).await?.is_empty());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn cfg_03_only_the_last_ten_are_kept() -> TestResult {
    each_database("cfg_03_opened_ten", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        for number in 0..=RECENTLY_OPENED_MOST {
            let key = key_in(ok(&site
                .create(&mut ada, &format!("Issue {number}"))
                .await?)?)?;
            open(&rig, &mut ada, "issue", &key, None).await?;
        }
        let shown = listed(&mut ada).await?;
        assert_eq!(shown.len(), RECENTLY_OPENED_MOST);
        assert_eq!(
            shown[0],
            pair("issue", &format!("Issue {RECENTLY_OPENED_MOST}"))
        );
        assert!(!shown.contains(&pair("issue", "Issue 0")), "{shown:?}");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn cfg_03_two_opens_at_the_same_moment_leave_at_most_ten() -> TestResult {
    each_database("cfg_03_opened_race", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let mut again = Browser::signed_in_as(&app, super::http::ADA_EMAIL).await?;
        let mut keys = Vec::new();
        for number in 0..=RECENTLY_OPENED_MOST {
            keys.push(key_in(ok(&site
                .create(&mut ada, &format!("Issue {number}"))
                .await?)?)?);
        }
        for key in &keys[..RECENTLY_OPENED_MOST - 1] {
            open(&rig, &mut ada, "issue", key, None).await?;
        }
        let (first, second) = tokio::join!(
            open(
                &rig,
                &mut ada,
                "issue",
                &keys[RECENTLY_OPENED_MOST - 1],
                None
            ),
            open(&rig, &mut again, "issue", &keys[RECENTLY_OPENED_MOST], None)
        );
        assert_eq!(first?.status, StatusCode::NO_CONTENT);
        assert_eq!(second?.status, StatusCode::NO_CONTENT);
        assert_eq!(listed(&mut ada).await?.len(), RECENTLY_OPENED_MOST);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn cfg_03_what_the_person_no_longer_sees_is_left_out_and_cannot_be_opened() -> TestResult {
    each_database("cfg_03_opened_sight", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let (mut bob, _) = site.person_in_acme(StartingRole::TeamMember, "bob").await?;
        let handbook = text_in(
            &created(&mut ada, acme, "page", "Handbook", None).await?,
            "id",
        )?;
        let salaries = text_in(
            &created(&mut ada, acme, "page", "Salaries", None).await?,
            "id",
        )?;
        for address in [&handbook, &salaries] {
            let done = open(&rig, &mut bob, "document", address, Some(acme)).await?;
            assert_eq!(done.status, StatusCode::NO_CONTENT, "{}", done.body);
        }
        assert_eq!(
            listed(&mut bob).await?,
            [pair("document", "Salaries"), pair("document", "Handbook")]
        );
        // A restriction that leaves Bob out hides the page from his list with no word and no gap,
        // and opening it is refused as one that is not there.
        restricted(&mut ada, acme, &salaries, &[design]).await?;
        assert_eq!(listed(&mut bob).await?, [pair("document", "Handbook")]);
        let hidden = open(&rig, &mut bob, "document", &salaries, Some(acme)).await?;
        assert_eq!(hidden.status, StatusCode::NOT_FOUND, "{}", hidden.body);
        // A page in the trash is left out too.
        ok(&ada
            .send("DELETE", &format!("{}/{handbook}", documents(acme)), None)
            .await?)?;
        assert!(listed(&mut bob).await?.is_empty());
        // A kind that is not the thing's, a project it is not in and a missing issue are refused the
        // same way.
        for (kind, target, project) in [
            ("document", "ZZZZZZZZ", Some(acme.as_str())),
            ("document", handbook.as_str(), Some("NOWHERE")),
            ("document", handbook.as_str(), None),
            ("issue", "ACME-ZZZZZ", None),
        ] {
            let refused = open(&rig, &mut bob, kind, target, project).await?;
            assert_eq!(refused.status, StatusCode::NOT_FOUND, "{}", refused.body);
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn cfg_03_an_access_key_reaches_no_route_of_recently_opened() -> TestResult {
    each_database("cfg_03_opened_keys", async |db| {
        a_key_is_turned_away_first(
            db,
            &[
                ("GET", OPENED.to_owned(), None),
                (
                    "PUT",
                    OPENED.to_owned(),
                    Some(json!({"kind": "issue", "target": "ACME-1"})),
                ),
            ],
        )
        .await
    })
    .await
}

#[tokio::test]
async fn priv_04_removal_deletes_the_persons_recently_opened() -> TestResult {
    each_database("priv_04_opened", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let (mut bob, bob_id) = site.person_in_acme(StartingRole::TeamMember, "bob").await?;
        let key = key_in(ok(&site.create(&mut ada, "Shared").await?)?)?;
        open(&rig, &mut bob, "issue", &key, None).await?;
        open(&rig, &mut ada, "issue", &key, None).await?;
        // *Download my data* holds the list of the person.
        assert!(
            rig.storage
                .kinds_of(bob_id)
                .await?
                .iter()
                .any(|kind| kind.kind == "recently_opened")
        );
        switch_off(&mut ada, bob_id).await?;
        let removed = remove(&mut ada, bob_id, json!({"comments": "keep"})).await?;
        assert_eq!(removed["status"], json!(204), "{removed}");
        let rows = rig
            .storage
            .person_rows(bob_id, "recently_opened", 0)
            .await?;
        assert!(rows.rows.is_empty(), "{:?}", rows.rows);
        assert_eq!(listed(&mut ada).await?, [pair("issue", "Shared")]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn cfg_03_a_row_of_an_issue_goes_when_it_is_deleted_for_good() -> TestResult {
    each_database("cfg_03_opened_purged", async |db| {
        use bb_app::context::Clock as _;
        use bb_app::issues::IssueStore as _;

        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let made = ok(&site.create(&mut ada, "Goes").await?)?.clone();
        let key = key_in(&made)?;
        open(&rig, &mut ada, "issue", &key, None).await?;
        assert_eq!(listed(&mut ada).await?.len(), 1);
        let ada_id = site.org.admin.id;
        assert_eq!(
            rig.storage
                .person_rows(ada_id, "recently_opened", 0)
                .await?
                .rows
                .len(),
            1
        );
        let deleted = ada
            .send(
                "DELETE",
                &format!("/api/v1/issues/{key}?version={}", made["version"]),
                None,
            )
            .await?;
        assert!(deleted.status.is_success(), "{}", deleted.body);
        // In the trash the row stays and is left out of the answer.
        assert!(listed(&mut ada).await?.is_empty());
        rig.clock.advance(5);
        rig.storage
            .purge_trashed_issues(rig.clock.now(), 100)
            .await?;
        let left = rig
            .storage
            .person_rows(ada_id, "recently_opened", 0)
            .await?;
        assert!(left.rows.is_empty(), "{:?}", left.rows);
        Ok(())
    })
    .await
}
