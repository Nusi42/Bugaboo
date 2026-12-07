//! Pins of documents over HTTP on SQLite and PostgreSQL (CFG-05, ADR-0050, decision 12, ADR-0051,
//! decision 7): a page, a file or a folder is pinned by its address in its project, shown by the
//! one rule of sight of documents, and left out, without a word, when the person no longer sees it.

use axum::http::StatusCode;
use bb_app::access::StartingRole;
use bb_testing::{Failure, TestResult, each_database};
use serde_json::json;

use super::documents_http::{created, documents};
use super::documents_restricted_http::{restrict, restricted};
use super::http::{Browser, Reply, rig_and_app};
use super::issues_site::{Site, ok, text_in};

const PINS: &str = "/api/v1/me/pins";
const ORDER: &str = "/api/v1/me/pins/order";

/// Pins the document or folder at `address` in `project`; the answer.
async fn pin(
    browser: &mut Browser,
    kind: &str,
    project: &str,
    address: &str,
) -> Result<Reply, Failure> {
    browser
        .send(
            "POST",
            PINS,
            Some(json!({"kind": kind, "target": address, "project": project})),
        )
        .await
}

/// The pins `browser` sees, as `(kind, name)` in order.
async fn shown(browser: &mut Browser) -> Result<Vec<(String, String)>, Failure> {
    let list = browser.send("GET", PINS, None).await?;
    Ok(ok(&list)?["items"]
        .as_array()
        .ok_or("no items")?
        .iter()
        .map(|item| {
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
async fn cfg_05_a_pin_of_a_document_the_person_no_longer_sees_is_left_out() -> TestResult {
    each_database("cfg_05_pins_documents", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let (mut bob, bob_id) = site.person_in_acme(StartingRole::TeamMember, "bob").await?;
        site.org.add_to_group(design, bob_id).await?;
        let (mut cleo, _) = site
            .person_in_acme(StartingRole::TeamMember, "cleo")
            .await?;
        let specs = text_in(
            &created(&mut ada, acme, "folder", "Specs", None).await?,
            "id",
        )?;
        let login = text_in(
            &created(&mut ada, acme, "page", "Login flow", Some(&specs)).await?,
            "id",
        )?;
        let handbook = text_in(
            &created(&mut ada, acme, "page", "Handbook", None).await?,
            "id",
        )?;
        for (kind, address) in [("folder", &specs), ("page", &login), ("page", &handbook)] {
            let pinned = pin(&mut bob, kind, acme, address).await?;
            assert_eq!(pinned.status, StatusCode::NO_CONTENT, "{}", pinned.body);
        }
        assert_eq!(
            shown(&mut bob).await?,
            [
                pair("folder", "Specs"),
                pair("page", "Login flow"),
                pair("page", "Handbook")
            ]
        );
        let list = ok(&bob.send("GET", PINS, None).await?)?.clone();
        assert_eq!(list["items"][1]["id"], json!(login));
        assert_eq!(list["items"][1]["short_name"], json!("ACME"));
        // Pinning what is pinned changes nothing; a pin is the person's own.
        let again = pin(&mut bob, "page", acme, &handbook).await?;
        assert_eq!(again.status, StatusCode::NO_CONTENT, "{}", again.body);
        assert!(shown(&mut cleo).await?.is_empty());
        // A kind that is not the document's, a project it is not in and a missing address are
        // refused as one that is not there.
        for (kind, project, address) in [
            ("file", acme.as_str(), handbook.as_str()),
            ("folder", acme.as_str(), handbook.as_str()),
            ("page", "NOWHERE", handbook.as_str()),
            ("page", acme.as_str(), "ZZZZZZZZ"),
        ] {
            let refused = pin(&mut bob, kind, project, address).await?;
            assert_eq!(refused.status, StatusCode::NOT_FOUND, "{}", refused.body);
        }
        // A restriction that leaves Bob out hides the folder and what is inside it from his pins,
        // with no word and no gap; Cleo, who is in no group, cannot pin it either.
        let other = site.org.group("Other").await?;
        site.org.add_to_group(other, site.org.admin.id).await?;
        restricted(&mut ada, acme, &specs, &[other]).await?;
        assert_eq!(shown(&mut bob).await?, [pair("page", "Handbook")]);
        let hidden = pin(&mut bob, "folder", acme, &specs).await?;
        assert_eq!(hidden.status, StatusCode::NOT_FOUND, "{}", hidden.body);
        // The order names only what the person sees.
        let order = bob
            .send(
                "PUT",
                ORDER,
                Some(json!({"pins": [{"kind": "page", "target": handbook, "project": acme}]})),
            )
            .await?;
        assert_eq!(order.status, StatusCode::NO_CONTENT, "{}", order.body);
        // The pins come back when the restriction goes: nothing was deleted.
        let version = ok(&bob_sees(&mut ada, acme, &specs).await?)?["version"]
            .as_i64()
            .ok_or("no version")?;
        ok(&restrict(&mut ada, acme, &specs, version, &[], false).await?)?;
        assert_eq!(
            shown(&mut bob).await?,
            [
                pair("folder", "Specs"),
                pair("page", "Login flow"),
                pair("page", "Handbook")
            ]
        );
        // A document in the trash is left out, and comes back when it is restored.
        let trashed = ada
            .send("DELETE", &format!("{}/{handbook}", documents(acme)), None)
            .await?;
        assert!(trashed.status.is_success(), "{}", trashed.body);
        assert_eq!(
            shown(&mut bob).await?,
            [pair("folder", "Specs"), pair("page", "Login flow")]
        );
        // Taking a pin away needs the pin to be seen; one that is not seen is simply not there.
        let removed = bob
            .send(
                "DELETE",
                &format!("{PINS}?kind=folder&target={specs}&project={acme}"),
                None,
            )
            .await?;
        assert_eq!(removed.status, StatusCode::NO_CONTENT, "{}", removed.body);
        assert_eq!(shown(&mut bob).await?, [pair("page", "Login flow")]);
        Ok(())
    })
    .await
}

/// A folder or document as `browser` sees it.
async fn bob_sees(browser: &mut Browser, project: &str, id: &str) -> Result<Reply, Failure> {
    super::documents_http::get(browser, project, id).await
}

#[tokio::test]
async fn cfg_05_a_pin_of_a_document_goes_when_it_is_deleted_for_good() -> TestResult {
    each_database("cfg_05_pins_documents_purged", async |db| {
        use bb_app::context::Clock as _;
        use bb_app::documents::DocumentStore as _;
        use bb_app::ports::PersonData as _;

        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (mut bob, bob_id) = site.person_in_acme(StartingRole::TeamMember, "bob").await?;
        let page = text_in(&created(&mut ada, acme, "page", "Plan", None).await?, "id")?;
        let folder = text_in(&created(&mut ada, acme, "folder", "Old", None).await?, "id")?;
        pin(&mut bob, "page", acme, &page).await?;
        pin(&mut bob, "folder", acme, &folder).await?;
        assert_eq!(
            rig.storage.person_rows(bob_id, "pin", 0).await?.rows.len(),
            2
        );
        for id in [&page, &folder] {
            ok(&ada
                .send("DELETE", &format!("{}/{id}", documents(acme)), None)
                .await?)?;
        }
        // In the trash a pin is left out and kept; only the end of the trash deletes it.
        assert!(shown(&mut bob).await?.is_empty());
        assert_eq!(
            rig.storage.person_rows(bob_id, "pin", 0).await?.rows.len(),
            2
        );
        rig.clock.advance(5);
        let now = rig.clock.now();
        let trashed: Vec<_> = rig
            .storage
            .projects_with_trashed_documents(now)
            .await?
            .into_iter()
            .map(|project| (project, None))
            .collect();
        rig.storage
            .purge_trashed_documents(now, &trashed, 100)
            .await?;
        rig.storage
            .purge_trashed_documents(now, &trashed, 100)
            .await?;
        let left = rig.storage.person_rows(bob_id, "pin", 0).await?;
        assert!(left.rows.is_empty(), "{:?}", left.rows);
        Ok(())
    })
    .await
}
