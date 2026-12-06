//! The keep period of documents over HTTP on SQLite and PostgreSQL (DOC-08, ADR-0045, amendment
//! 2026-12-04):
//! nothing inside a project's keep period is deleted for good, a project may lengthen the period
//! and not shorten it, an administrator deletes documents past it with *Delete them*, only those
//! they see (ADR-0051, decision 7), and a folder stays while a document below it is kept.

use axum::http::StatusCode;
use bb_app::access::StartingRole;
use bb_core::event::{EntityRef, RecordKind};
use bb_core::id::EntityId;
use bb_core::sign_in::SecurityAction;
use bb_testing::{Failure, TestResult, each_database};
use serde_json::{Value, json};

use super::documents_http::{change, created, documents, get};
use super::documents_restricted_http::restricted;
use super::documents_versions_more_http::page_with;
use super::http::{ADA_EMAIL, Browser, Reply, rig_and_app};
use super::issues_site::{PROJECTS, Site, ok, text_in};
use super::rig::Rig;

/// The key of the setting of the keep period of documents.
const KEEP: &str = "keeping.document-years";

/// One day in seconds.
const DAY: i64 = 24 * 3600;

/// Sets the keep period of the documents of `project` (none: the organization's); the answer.
async fn keep_years(
    browser: &mut Browser,
    project: Option<&str>,
    years: i64,
) -> Result<Reply, Failure> {
    let path = match project {
        Some(project) => format!("{PROJECTS}/{project}/settings/{KEEP}"),
        None => format!("/api/v1/settings/{KEEP}"),
    };
    browser
        .send("PUT", &path, Some(json!({"value": years})))
        .await
}

/// Whether events about the document with the record `record` are still stored: they go with the
/// document when it is deleted for good.
async fn stored(rig: &Rig, record: &str) -> Result<bool, Failure> {
    stored_of(rig, RecordKind::Document, record).await
}

/// Whether events about the record `record` of `kind` are still stored.
async fn stored_of(rig: &Rig, kind: RecordKind, record: &str) -> Result<bool, Failure> {
    let about = EntityRef {
        kind: kind.into(),
        id: record.parse::<EntityId>()?,
    };
    Ok(!rig.database.events_about(&about, 1).await?.is_empty())
}

/// A second project, BETA; its ID.
async fn beta(browser: &mut Browser) -> Result<String, Failure> {
    let made = browser
        .send(
            "POST",
            PROJECTS,
            Some(json!({"short_name": "BETA", "name": "Beta"})),
        )
        .await?;
    text_in(ok(&made)?, "id")
}

#[tokio::test]
async fn doc_08_nothing_inside_a_projects_keep_period_is_deleted_for_good() -> TestResult {
    each_database("doc_08_kept", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let beta = beta(&mut ada).await?;
        ok(&keep_years(&mut ada, Some(acme), 2).await?)?;
        let (kept, kept_record) = page_with(&mut ada, acme, &["Contract."]).await?;
        // Inside the period no version is deleted for good.
        let refused = ada
            .send(
                "DELETE",
                &format!("{}/{kept}/versions/1", documents(acme)),
                None,
            )
            .await?;
        assert_eq!(refused.code(), "document.version-kept", "{}", refused.body);
        let other = created(&mut ada, &beta, "page", "Notes", None).await?;
        let (other, other_record) = (text_in(&other, "id")?, text_in(&other, "record_id")?);
        for (project, id) in [(acme.as_str(), &kept), (beta.as_str(), &other)] {
            ok(&ada
                .send("DELETE", &format!("{}/{id}", documents(project)), None)
                .await?)?;
        }
        // After the period of the trash, the page of BETA goes; the page of ACME stays, hidden.
        rig.clock.advance(31 * DAY);
        super::files_http::run_jobs(&rig).await?;
        assert!(!stored(&rig, &other_record).await?);
        assert!(stored(&rig, &kept_record).await?);
        let mut ada = Browser::signed_in_as(&app, ADA_EMAIL).await?;
        let hidden = get(&mut ada, acme, &kept).await?;
        assert_eq!(hidden.status, StatusCode::NOT_FOUND, "{}", hidden.body);
        let restore = ada
            .send("POST", &format!("{}/{kept}/restore", documents(acme)), None)
            .await?;
        assert_eq!(restore.status, StatusCode::NOT_FOUND, "{}", restore.body);
        // After the keep period it goes too.
        rig.clock.advance(2 * 366 * DAY);
        super::files_http::run_jobs(&rig).await?;
        assert!(!stored(&rig, &kept_record).await?);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_08_a_project_may_lengthen_the_keep_period_and_not_shorten_it() -> TestResult {
    each_database("doc_08_lengthen", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        ok(&keep_years(&mut ada, None, 3).await?)?;
        let shorter = keep_years(&mut ada, Some(acme), 2).await?;
        assert_eq!(
            shorter.code(),
            "document.keep-too-short",
            "{}",
            shorter.body
        );
        ok(&keep_years(&mut ada, Some(acme), 5).await?)?;
        // A project lead lengthens it too; a team member may not.
        let (mut lea, _) = site
            .person_called(StartingRole::ProjectLead, "lea", "Lea Lind")
            .await?;
        ok(&keep_years(&mut lea, Some(acme), 6).await?)?;
        let (mut tim, _) = site
            .person_called(StartingRole::TeamMember, "tim", "Tim Teller")
            .await?;
        let refused = keep_years(&mut tim, Some(acme), 7).await?;
        assert!(!refused.status.is_success(), "{}", refused.body);
        // The period counts: a version of four years ago is inside the project's six.
        let (page, _) = page_with(&mut ada, acme, &["One."]).await?;
        rig.clock.advance(4 * 366 * DAY);
        let mut ada = Browser::signed_in_as(&app, ADA_EMAIL).await?;
        let kept = ada
            .send(
                "DELETE",
                &format!("{}/{page}/versions/1", documents(acme)),
                None,
            )
            .await?;
        assert_eq!(kept.code(), "document.version-kept", "{}", kept.body);
        Ok(())
    })
    .await
}

/// The count of documents of a project past their keep period; the answer.
async fn past(browser: &mut Browser, project: Option<&str>) -> Result<Reply, Failure> {
    let path = match project {
        Some(project) => format!("/api/v1/admin/keep-rules/documents/past?project={project}"),
        None => "/api/v1/admin/keep-rules/documents/past".to_owned(),
    };
    browser.send("GET", &path, None).await
}

/// *Delete them* for the documents of `project` past their period before `before`; the answer.
async fn delete_past(browser: &mut Browser, project: &str, before: &str) -> Result<Reply, Failure> {
    browser
        .send(
            "POST",
            &format!(
                "/api/v1/admin/keep-rules/documents/delete-past?before={before}&project={project}"
            ),
            None,
        )
        .await
}

#[tokio::test]
async fn doc_08_an_administrator_deletes_documents_past_their_period_with_delete_them() -> TestResult
{
    each_database("doc_08_delete_them", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let beta = beta(&mut ada).await?;
        ok(&keep_years(&mut ada, Some(acme), 1).await?)?;
        let (mut tim, _) = site
            .person_called(StartingRole::TeamMember, "tim", "Tim Teller")
            .await?;
        let old = created(&mut tim, acme, "page", "Old notes", None).await?;
        let old = text_in(&old, "id")?;
        created(&mut tim, &beta, "page", "Beta notes", None).await?;
        let renamed = created(&mut tim, acme, "page", "Renamed notes", None).await?;
        let renamed = text_in(&renamed, "id")?;
        rig.clock.advance(367 * DAY);
        let mut ada = Browser::signed_in_as(&app, ADA_EMAIL).await?;
        let fresh = created(&mut ada, acme, "page", "Fresh notes", None).await?;
        let fresh = text_in(&fresh, "id")?;
        // A document changed inside the period is not past it, though its version is old.
        ok(&change(
            &mut ada,
            acme,
            &renamed,
            json!({"version": 1, "name": "Notes"}),
        )
        .await?)?;
        // Documents need their project, and only an administrator counts them.
        let without = past(&mut ada, None).await?;
        assert_eq!(without.status, StatusCode::BAD_REQUEST, "{}", without.body);
        let mut tim = Browser::signed_in_as(&app, "tim@example.test").await?;
        let refused = past(&mut tim, Some(acme)).await?;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
        let counted = past(&mut ada, Some(acme)).await?;
        let counted: Value = ok(&counted)?.clone();
        assert_eq!(counted["total"], 1, "{counted}");
        // A project kept for *none* offers nothing.
        let none = past(&mut ada, Some(&beta)).await?;
        assert_eq!(ok(&none)?["total"], 0, "{}", none.body);
        let before = counted["before"].as_str().ok_or("no date")?;
        let deleted = delete_past(&mut ada, acme, before).await?;
        assert_eq!(ok(&deleted)?["deleted"], 1, "{}", deleted.body);
        assert_eq!(
            get(&mut ada, acme, &old).await?.status,
            StatusCode::NOT_FOUND
        );
        ok(&get(&mut ada, acme, &fresh).await?)?;
        ok(&get(&mut ada, acme, &renamed).await?)?;
        let entries = rig.database.security_log_entries(0, 1000).await?;
        let logged = entries
            .iter()
            .filter(|entry| entry.action.as_str() == SecurityAction::DocumentsDeleted.code())
            .count();
        assert_eq!(logged, 1);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_08_delete_them_counts_and_deletes_only_what_the_administrator_sees() -> TestResult {
    each_database("doc_08_delete_them_sight", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        ok(&keep_years(&mut ada, Some(acme), 1).await?)?;
        let board = site.org.group("Board").await?;
        site.org.add_to_group(board, site.org.admin.id).await?;
        let legal = created(&mut ada, acme, "folder", "Legal", None).await?;
        let legal = text_in(&legal, "id")?;
        let lease = created(&mut ada, acme, "page", "Lease", Some(&legal)).await?;
        let lease = text_in(&lease, "record_id")?;
        created(&mut ada, acme, "page", "Open notes", None).await?;
        restricted(&mut ada, acme, &legal, &[board]).await?;
        site.org.remove_from_group(board, site.org.admin.id).await?;
        rig.clock.advance(367 * DAY);
        let mut ada = Browser::signed_in_as(&app, ADA_EMAIL).await?;
        // Outside the group of the folder, Ada counts and deletes only the open page.
        let counted = past(&mut ada, Some(acme)).await?;
        let counted: Value = ok(&counted)?.clone();
        assert_eq!(counted["total"], 1, "{counted}");
        let before = counted["before"].as_str().ok_or("no date")?;
        let deleted = delete_past(&mut ada, acme, before).await?;
        assert_eq!(ok(&deleted)?["deleted"], 1, "{}", deleted.body);
        // The restricted page stays for an administrator in the group of its folder.
        assert!(stored(&rig, &lease).await?);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_08_a_folder_stays_while_a_document_below_it_is_kept() -> TestResult {
    each_database("doc_08_folder_kept", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        ok(&keep_years(&mut ada, Some(acme), 2).await?)?;
        let mut parent = None;
        let mut folders = Vec::new();
        for name in ["Contracts", "2026", "Signed"] {
            let made = created(&mut ada, acme, "folder", name, parent.as_deref()).await?;
            folders.push(text_in(&made, "record_id")?);
            parent = Some(text_in(&made, "id")?);
        }
        let page = created(&mut ada, acme, "page", "Lease", parent.as_deref()).await?;
        let page = text_in(&page, "record_id")?;
        let top = first_address(&mut ada, acme).await?;
        ok(&ada
            .send("DELETE", &format!("{}/{top}", documents(acme)), None)
            .await?)?;
        // After the trash's period the kept page keeps every folder above it.
        rig.clock.advance(31 * DAY);
        super::files_http::run_jobs(&rig).await?;
        assert!(stored(&rig, &page).await?);
        for folder in &folders {
            assert!(stored_of(&rig, RecordKind::DocumentFolder, folder).await?);
        }
        // After the keep period they all go, from the bottom up.
        rig.clock.advance(2 * 366 * DAY);
        super::files_http::run_jobs(&rig).await?;
        assert!(!stored(&rig, &page).await?);
        for folder in &folders {
            assert!(!stored_of(&rig, RecordKind::DocumentFolder, folder).await?);
        }
        Ok(())
    })
    .await
}

/// The address of the first folder at the top of the project's documents.
async fn first_address(browser: &mut Browser, project: &str) -> Result<String, Failure> {
    let listed = browser.send("GET", &documents(project), None).await?;
    ok(&listed)?["items"][0]["id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "no folder".into())
}
