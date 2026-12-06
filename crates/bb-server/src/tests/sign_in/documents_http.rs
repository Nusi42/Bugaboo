//! The documents of a project over HTTP on SQLite and PostgreSQL (DOC-01, DOC-02, DOC-07, DOC-08,
//! ADR-0051): folders nested to any depth with pages and files, names used once among siblings, an
//! address that a rename and a move keep, the limits counted inside the change, a version for every
//! save and upload, a page saved only under its edit lock, a download judged again, the trash, and
//! the statements of a folder and of a page with its versions (PERF-N1).

use axum::http::StatusCode;
use bb_app::access::StartingRole;
use bb_app::context::SystemIds;
use bb_core::document::{
    DOCUMENTS_PER_PROJECT_MAX, Document, DocumentAddress, EntryKind, FOLDER_CHILDREN_MAX, Folder,
};
use bb_core::files::PART_BYTES;
use bb_core::id::{DocumentId, FolderId, IdSource, ProjectId, UserId};
use bb_core::version::FIRST_VERSION;
use bb_testing::{Failure, TestResult, each_database};
use jiff::Timestamp;
use serde_json::{Value, json};

use super::http::{ADA_EMAIL, Browser, Reply, rig_and_app};
use super::issues_site::{PROJECTS, Site, ok, text_in};
use super::policy_rig::Member;
use super::rig::Rig;

pub(super) const LOCKS: &str = "/api/v1/edit-locks";
pub(super) const DRAFTS: &str = "/api/v1/drafts";
pub(super) const UPLOADS: &str = "/api/v1/uploads";
pub(super) const ADA_EDITOR: &str = "7c1d2e3f-4a5b-4c6d-8e7f-a0b1c2d3e4f5";
pub(super) const BOB_EDITOR: &str = "8d2e3f4a-5b6c-4d7e-8f9a-b0c1d2e3f4a5";

/// The address of the documents of a project.
pub(super) fn documents(project: &str) -> String {
    format!("{PROJECTS}/{project}/documents")
}

/// Makes a folder or a page in `folder` (none: the top); the answer.
pub(super) async fn create(
    browser: &mut Browser,
    project: &str,
    kind: &str,
    name: &str,
    folder: Option<&str>,
) -> Result<Reply, Failure> {
    let mut body = json!({"kind": kind, "name": name});
    if let Some(folder) = folder {
        body["folder"] = json!(folder);
    }
    browser.send("POST", &documents(project), Some(body)).await
}

/// Makes a folder or a page that has to be made; its answer.
pub(super) async fn created(
    browser: &mut Browser,
    project: &str,
    kind: &str,
    name: &str,
    folder: Option<&str>,
) -> Result<Value, Failure> {
    Ok(ok(&create(browser, project, kind, name, folder).await?)?.clone())
}

/// What a folder (none: the top) holds, by name.
pub(super) async fn names_in(
    browser: &mut Browser,
    project: &str,
    folder: Option<&str>,
) -> Result<Vec<String>, Failure> {
    let path = match folder {
        Some(folder) => format!("{}?folder={folder}", documents(project)),
        None => documents(project),
    };
    let listed = browser.send("GET", &path, None).await?;
    Ok(ok(&listed)?["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item["name"].as_str().map(str::to_owned))
        .collect())
}

/// One folder or document.
pub(super) async fn get(browser: &mut Browser, project: &str, id: &str) -> Result<Reply, Failure> {
    browser
        .send("GET", &format!("{}/{id}", documents(project)), None)
        .await
}

/// Uploads a file into `folder` (none: the top), or a new version of `document`; the answer of
/// the finish.
pub(super) async fn upload(
    browser: &mut Browser,
    project: &str,
    target: (&str, Option<&str>),
    name: &str,
    bytes: &[u8],
    note: Option<&str>,
) -> Result<Reply, Failure> {
    upload_finishing(
        browser,
        project,
        (target, name, bytes),
        json!({"note": note}),
    )
    .await
}

/// Uploads a file as [`upload`] does, finishing it with `finish`; the answer of the start when it
/// was refused, or of the finish.
pub(super) async fn upload_finishing(
    browser: &mut Browser,
    project: &str,
    (target, name, bytes): ((&str, Option<&str>), &str, &[u8]),
    finish: Value,
) -> Result<Reply, Failure> {
    let mut body = json!({"name": name, "size": bytes.len()});
    body[target.0] = json!(target.1);
    let started = browser
        .send(
            "POST",
            &format!("{}/uploads", documents(project)),
            Some(body),
        )
        .await?;
    if !started.status.is_success() {
        return Ok(started);
    }
    let upload = text_in(ok(&started)?, "id")?;
    for (index, piece) in bytes.chunks(PART_BYTES).enumerate() {
        let sent = browser
            .send_bytes(
                "PUT",
                &format!("{UPLOADS}/{upload}?offset={}", index * PART_BYTES),
                piece.to_vec(),
            )
            .await?;
        ok(&sent)?;
    }
    browser
        .send(
            "POST",
            &format!("/api/v1/document-uploads/{upload}/finish"),
            Some(finish),
        )
        .await
}

/// The edit lock of a page taken by an editor: the answer.
pub(super) async fn lock(
    browser: &mut Browser,
    record: &str,
    editor: &str,
) -> Result<Reply, Failure> {
    browser
        .send(
            "POST",
            LOCKS,
            Some(json!({
                "target": {"record": {"kind": "document", "id": record}, "part": "page"},
                "editor_id": editor,
            })),
        )
        .await
}

/// The token of a lock that was taken.
pub(super) fn token_of(reply: &Reply) -> Result<String, Failure> {
    assert_eq!(reply.body["kind"], "taken", "{}", reply.body);
    text_in(ok(reply)?, "lock_token")
}

/// Saves the text of a page with the token and the version; the answer.
pub(super) async fn save(
    browser: &mut Browser,
    project: &str,
    page: &str,
    (version, token): (i64, &str),
    text: &str,
    note: Option<&str>,
) -> Result<Reply, Failure> {
    browser
        .send(
            "PUT",
            &format!("{}/{page}/page", documents(project)),
            Some(json!({"version": version, "lock_token": token, "text": text, "note": note})),
        )
        .await
}

/// The versions of a document, newest first.
pub(super) async fn versions(
    browser: &mut Browser,
    project: &str,
    id: &str,
) -> Result<Vec<Value>, Failure> {
    let listed = browser
        .send(
            "GET",
            &format!("{}/{id}/versions", documents(project)),
            None,
        )
        .await?;
    Ok(ok(&listed)?["items"]
        .as_array()
        .cloned()
        .unwrap_or_default())
}

/// Moves or renames; the answer.
pub(super) async fn change(
    browser: &mut Browser,
    project: &str,
    id: &str,
    body: Value,
) -> Result<Reply, Failure> {
    browser
        .send("PATCH", &format!("{}/{id}", documents(project)), Some(body))
        .await
}

#[tokio::test]
async fn doc_01_a_project_has_folders_pages_and_files_nested_to_any_depth() -> TestResult {
    each_database("doc_01_nested", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let mut parent: Option<String> = None;
        let mut path = Vec::new();
        for depth in 0..6 {
            let name = format!("Level {depth}");
            let folder = created(&mut ada, acme, "folder", &name, parent.as_deref()).await?;
            assert_eq!(folder["kind"], "folder", "{folder}");
            assert_eq!(folder["folder"], json!(parent), "{folder}");
            let id = text_in(&folder, "id")?;
            path.push(id.clone());
            parent = Some(id);
        }
        let deepest = parent.as_deref();
        let mut page = json!({"kind": "page", "name": "Login flow", "text": "# Steps\n\n1. Open"});
        page["folder"] = json!(deepest);
        let made_page = ada.send("POST", &documents(acme), Some(page)).await?;
        let page = ok(&made_page)?.clone();
        assert_eq!(page["page"]["text"], "# Steps\n\n1. Open", "{page}");
        assert!(
            page["page"]["html"]
                .as_str()
                .is_some_and(|html| html.contains("<h1>")),
            "{page}"
        );
        let file = upload(
            &mut ada,
            acme,
            ("folder", deepest),
            "notes.txt",
            b"Plain notes.",
            None,
        )
        .await?;
        let file = ok(&file)?.clone();
        assert_eq!(file["kind"], "file", "{file}");
        assert_eq!(file["file"]["name"], "notes.txt");
        assert_eq!(file["file"]["size"], 12);
        // Each folder holds the next; the deepest holds the page and the file, folders first.
        assert_eq!(names_in(&mut ada, acme, None).await?, ["Level 0"]);
        for (depth, folder) in path.iter().enumerate().take(5) {
            assert_eq!(
                names_in(&mut ada, acme, Some(folder)).await?,
                [format!("Level {}", depth + 1)]
            );
        }
        assert_eq!(
            names_in(&mut ada, acme, deepest).await?,
            ["Login flow", "notes.txt"]
        );
        // The file downloads through its signed link.
        let link = file["file"]["download_url"].as_str().ok_or("no link")?;
        let fetched = ada.fetch(link).await?;
        assert_eq!(fetched.status, StatusCode::OK);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_01_names_are_unique_among_siblings_and_a_folder_cannot_move_into_itself() -> TestResult
{
    each_database("doc_01_names_and_moves", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let specs = created(&mut ada, acme, "folder", "Specs", None).await?;
        let specs_id = text_in(&specs, "id")?;
        // A page may not take the name of a folder beside it, compared as names of fields are.
        let twin = create(&mut ada, acme, "page", "  SPECS ", None).await?;
        assert_eq!(twin.status, StatusCode::CONFLICT, "{}", twin.body);
        assert_eq!(twin.code(), "document.name-taken");
        // The same name in another folder is fine.
        let inner = created(&mut ada, acme, "folder", "Specs", Some(&specs_id)).await?;
        let inner_id = text_in(&inner, "id")?;
        let deep = created(&mut ada, acme, "folder", "Deep", Some(&inner_id)).await?;
        let deep_id = text_in(&deep, "id")?;
        // A name with a slash is no name.
        let slash = create(&mut ada, acme, "page", "a/b", None).await?;
        assert_eq!(slash.status, StatusCode::BAD_REQUEST, "{}", slash.body);
        // A folder cannot move into itself or below itself.
        for target in [&specs_id, &inner_id, &deep_id] {
            let moved = change(
                &mut ada,
                acme,
                &specs_id,
                json!({"version": 1, "folder": target}),
            )
            .await?;
            assert_eq!(moved.status, StatusCode::CONFLICT, "{}", moved.body);
            assert_eq!(moved.code(), "document.into-itself");
        }
        // A rename to the name of a sibling is refused.
        created(&mut ada, acme, "page", "Runbook", None).await?;
        let renamed = change(
            &mut ada,
            acme,
            &specs_id,
            json!({"version": 1, "name": "runbook"}),
        )
        .await?;
        assert_eq!(renamed.code(), "document.name-taken", "{}", renamed.body);
        // A move where the name is taken is refused too, and to the top it goes.
        let out = change(
            &mut ada,
            acme,
            &inner_id,
            json!({"version": 1, "folder": null}),
        )
        .await?;
        assert_eq!(out.code(), "document.name-taken", "{}", out.body);
        let out = change(
            &mut ada,
            acme,
            &deep_id,
            json!({"version": 1, "folder": null}),
        )
        .await?;
        assert_eq!(ok(&out)?["folder"], Value::Null);
        assert_eq!(
            names_in(&mut ada, acme, None).await?,
            ["Deep", "Specs", "Runbook"]
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_01_a_document_keeps_its_address_through_a_rename_and_a_move() -> TestResult {
    each_database("doc_01_address", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let one = text_in(&created(&mut ada, acme, "folder", "One", None).await?, "id")?;
        let two = text_in(&created(&mut ada, acme, "folder", "Two", None).await?, "id")?;
        let page = created(&mut ada, acme, "page", "Login flow", Some(&one)).await?;
        let id = text_in(&page, "id")?;
        assert!(id.parse::<DocumentAddress>().is_ok(), "{id}");
        let moved = change(
            &mut ada,
            acme,
            &id,
            json!({"version": 1, "name": "Sign-in flow", "folder": two}),
        )
        .await?;
        assert_eq!(ok(&moved)?["id"], json!(id));
        let found = get(&mut ada, acme, &id).await?;
        let found = ok(&found)?;
        assert_eq!(found["name"], "Sign-in flow");
        assert_eq!(found["folder"], json!(two));
        assert_eq!(found["version"], 2);
        // The address of another project names nothing there.
        let ops = ada
            .send(
                "POST",
                PROJECTS,
                Some(json!({"short_name": "OPS", "name": "Ops"})),
            )
            .await?;
        let ops = text_in(ok(&ops)?, "id")?;
        assert_eq!(
            get(&mut ada, &ops, &id).await?.status,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            get(&mut ada, acme, "ZZZZZZZZ").await?.status,
            StatusCode::NOT_FOUND
        );
        Ok(())
    })
    .await
}

/// `count` pages at the top of `project` or in `folder`, stored without their versions.
fn pages(
    project: ProjectId,
    folder: Option<FolderId>,
    count: usize,
    person: UserId,
) -> Result<Vec<Document>, Failure> {
    let mut ids = SystemIds;
    let now = Timestamp::UNIX_EPOCH;
    (0..count)
        .map(|number| {
            Ok(Document {
                id: DocumentId::generate(&mut ids)?,
                address: DocumentAddress::from_random(ids.random()),
                project,
                folder,
                kind: EntryKind::Page,
                name: format!("Page {number}"),
                made_by: person,
                made_at: now,
                changed_by: person,
                changed_at: now,
                deleted_at: None,
                deleted_with: None,
                version: FIRST_VERSION,
            })
        })
        .collect()
}

/// Two pages made at the same moment by two browsers of Ada: the answers.
async fn two_at_once(
    app: &axum::Router,
    project: &str,
    folder: Option<&str>,
) -> Result<(Reply, Reply), Failure> {
    let mut first = Browser::signed_in_as(app, ADA_EMAIL).await?;
    let mut second = Browser::signed_in_as(app, ADA_EMAIL).await?;
    let (one, other) = tokio::join!(
        create(&mut first, project, "page", "First of two", folder),
        create(&mut second, project, "page", "Second of two", folder)
    );
    Ok((one?, other?))
}

#[tokio::test]
async fn doc_01_the_limits_of_a_project_and_a_folder_are_counted_inside_the_change() -> TestResult {
    each_database("doc_01_limits", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme: ProjectId = site.acme.parse().map_err(|_| "no project ID")?;
        let person = site.org.admin.id;
        // A folder one short of full: of two pages made at the same moment, one goes in.
        let full = created(&mut ada, &site.acme, "folder", "Full", None).await?;
        let full_id = text_in(&full, "id")?;
        let record: FolderId = text_in(&full, "record_id")?
            .parse()
            .map_err(|_| "no folder ID")?;
        let inside = pages(acme, Some(record), FOLDER_CHILDREN_MAX - 1, person)?;
        rig.database.seed_documents(&[], &inside).await?;
        let (one, other) = two_at_once(&app, &site.acme, Some(&full_id)).await?;
        let mut codes = [one.code().to_owned(), other.code().to_owned()];
        codes.sort();
        assert!(
            one.status.is_success() ^ other.status.is_success(),
            "one of two is made"
        );
        assert!(
            codes.contains(&"document.folder-full".to_owned()),
            "{codes:?}"
        );
        // A project one short of its most documents, spread over folders of their own.
        let mut folders = Vec::new();
        let mut documents = Vec::new();
        let mut ids = SystemIds;
        let left = DOCUMENTS_PER_PROJECT_MAX - FOLDER_CHILDREN_MAX - 1;
        for start in (0..left).step_by(FOLDER_CHILDREN_MAX) {
            let folder = Folder {
                id: FolderId::generate(&mut ids)?,
                address: DocumentAddress::from_random(ids.random()),
                project: acme,
                parent: None,
                name: format!("Filled {start}"),
                made_by: person,
                made_at: Timestamp::UNIX_EPOCH,
                changed_by: person,
                changed_at: Timestamp::UNIX_EPOCH,
                deleted_at: None,
                deleted_with: None,
                version: FIRST_VERSION,
            };
            let count = FOLDER_CHILDREN_MAX.min(left - start);
            documents.extend(pages(acme, Some(folder.id), count, person)?);
            folders.push(folder);
        }
        rig.database.seed_documents(&folders, &documents).await?;
        let (one, other) = two_at_once(&app, &site.acme, None).await?;
        assert!(
            one.status.is_success() ^ other.status.is_success(),
            "one of two is made"
        );
        let refused = if one.status.is_success() { other } else { one };
        assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
        assert_eq!(refused.code(), "document.too-many");
        // A folder counts no document of the project.
        ok(&create(&mut ada, &site.acme, "folder", "Still room", None).await?)?;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_01_a_download_checks_the_document_again() -> TestResult {
    each_database("doc_01_download", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let file = upload(&mut ada, acme, ("folder", None), "jam.txt", b"Jams.", None).await?;
        let id = text_in(ok(&file)?, "id")?;
        // Bob may see the documents of ACME as a Viewer.
        let created = rig
            .person_called(&site.org.admin.session, "bob@example.test", "Bob Builder")
            .await?;
        let bob_member = Member {
            id: created.person.id,
            session: created.session_token,
        };
        let given = site
            .org
            .give(
                &bob_member,
                site.role_id(StartingRole::Viewer)
                    .parse()
                    .map_err(|_| "no role ID")?,
                acme.parse().map_err(|_| "no project ID")?,
            )
            .await?;
        let mut bob = Browser::signed_in_as(&app, "bob@example.test").await?;
        let seen = get(&mut bob, acme, &id).await?;
        let link = ok(&seen)?["file"]["download_url"]
            .as_str()
            .ok_or("no link")?
            .to_owned();
        assert_eq!(bob.fetch(&link).await?.status, StatusCode::OK);
        // A link of a document is no link of an attachment.
        let as_attachment = link.replace("/document-files/", "/files/");
        assert_eq!(
            bob.fetch(&as_attachment).await?.status,
            StatusCode::NOT_FOUND
        );
        // *See documents* goes: the link still within its five minutes opens nothing.
        rig.api()
            .remove_assignment(
                Rig::info(),
                bb_app::roles::RemoveAssignment {
                    session_token: site.org.admin.session.clone(),
                    assignment: given.id,
                },
            )
            .await?;
        assert_eq!(bob.fetch(&link).await?.status, StatusCode::NOT_FOUND);
        // A document in the trash opens nothing either.
        let fresh = get(&mut ada, acme, &id).await?;
        let own = ok(&fresh)?["file"]["download_url"]
            .as_str()
            .ok_or("no link")?
            .to_owned();
        assert_eq!(ada.fetch(&own).await?.status, StatusCode::OK);
        let deleted = ada
            .send("DELETE", &format!("{}/{id}", documents(acme)), None)
            .await?;
        ok(&deleted)?;
        assert_eq!(ada.fetch(&own).await?.status, StatusCode::NOT_FOUND);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_08_a_deleted_folder_goes_to_the_trash_with_what_it_holds_and_comes_back_whole()
-> TestResult {
    each_database("doc_08_trash_whole", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let top = text_in(&created(&mut ada, acme, "folder", "Top", None).await?, "id")?;
        let inner = text_in(
            &created(&mut ada, acme, "folder", "Inner", Some(&top)).await?,
            "id",
        )?;
        let page = text_in(
            &created(&mut ada, acme, "page", "Page", Some(&inner)).await?,
            "id",
        )?;
        let deleted = ada
            .send("DELETE", &format!("{}/{top}", documents(acme)), None)
            .await?;
        assert_eq!(ok(&deleted)?["in_trash"], true);
        assert!(names_in(&mut ada, acme, None).await?.is_empty());
        for id in [&inner, &page] {
            assert_eq!(ok(&get(&mut ada, acme, id).await?)?["in_trash"], true);
        }
        // Only what was deleted on its own comes back by itself.
        let alone = ada
            .send("POST", &format!("{}/{page}/restore", documents(acme)), None)
            .await?;
        assert_eq!(alone.status, StatusCode::NOT_FOUND, "{}", alone.body);
        let restored = ada
            .send("POST", &format!("{}/{top}/restore", documents(acme)), None)
            .await?;
        assert_eq!(ok(&restored)?["in_trash"], false);
        assert_eq!(names_in(&mut ada, acme, Some(&inner)).await?, ["Page"]);
        assert_eq!(names_in(&mut ada, acme, Some(&top)).await?, ["Inner"]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_08_restoring_a_folder_brings_back_only_what_was_deleted_with_it() -> TestResult {
    each_database("doc_08_trash_only_with", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let top = text_in(&created(&mut ada, acme, "folder", "Top", None).await?, "id")?;
        let before = text_in(
            &created(&mut ada, acme, "page", "Before", Some(&top)).await?,
            "id",
        )?;
        created(&mut ada, acme, "page", "With", Some(&top)).await?;
        let delete = |id: &str| format!("{}/{id}", documents(acme));
        ok(&ada.send("DELETE", &delete(&before), None).await?)?;
        ok(&ada.send("DELETE", &delete(&top), None).await?)?;
        // The page deleted before cannot come back while its folder is in the trash.
        let early = ada
            .send("POST", &format!("{}/restore", delete(&before)), None)
            .await?;
        assert_eq!(early.code(), "document.folder-in-trash", "{}", early.body);
        ok(&ada
            .send("POST", &format!("{}/restore", delete(&top)), None)
            .await?)?;
        assert_eq!(names_in(&mut ada, acme, Some(&top)).await?, ["With"]);
        assert_eq!(ok(&get(&mut ada, acme, &before).await?)?["in_trash"], true);
        ok(&ada
            .send("POST", &format!("{}/restore", delete(&before)), None)
            .await?)?;
        assert_eq!(
            names_in(&mut ada, acme, Some(&top)).await?,
            ["Before", "With"]
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_08_the_trash_of_documents_empties_itself_after_its_period_and_the_file_goes_with_it()
-> TestResult {
    each_database("doc_08_trash_purged", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let folder = text_in(&created(&mut ada, acme, "folder", "Old", None).await?, "id")?;
        let file = upload(
            &mut ada,
            acme,
            ("folder", Some(&folder)),
            "old.txt",
            b"Old words.",
            None,
        )
        .await?;
        let file = text_in(ok(&file)?, "id")?;
        ok(&ada
            .send("DELETE", &format!("{}/{folder}", documents(acme)), None)
            .await?)?;
        let period = bb_core::keeping::rule(bb_core::keeping::KeepKind::DocumentTrash)
            .length(&bb_core::settings::Layers::default());
        // A day before the end of the period, everything is still there.
        rig.clock
            .advance(bb_core::time::days(period.count).as_secs() - 24 * 3600);
        super::files_http::run_jobs(&rig).await?;
        let mut ada = Browser::signed_in_as(&app, ADA_EMAIL).await?;
        assert_eq!(ok(&get(&mut ada, acme, &file).await?)?["in_trash"], true);
        assert_eq!(rig.files_on_disk("content").len(), 1);
        // After it, the folder, the file and its version are gone, and so are the bytes.
        rig.clock.advance(2 * 24 * 3600);
        super::files_http::run_jobs(&rig).await?;
        let mut ada = Browser::signed_in_as(&app, ADA_EMAIL).await?;
        for id in [&folder, &file] {
            assert_eq!(get(&mut ada, acme, id).await?.status, StatusCode::NOT_FOUND);
        }
        assert!(rig.files_on_disk("content").is_empty());
        Ok(())
    })
    .await
}
