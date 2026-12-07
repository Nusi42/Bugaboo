//! The example requests of the routes of the documents of a project (DOC-01, DOC-03, SEC-MATRIX):
//! each works on a folder, page or file of the target project that the administrator of the matrix
//! made for it, so every actor meets the same kind of document and a refusal is the refusal of the
//! permission. A route that names an upload or a signed link names the actor's own where the actor
//! may make one, and else one that is not theirs: an upload and a link belong to one person.

use bb_app::access::Permission;
use bb_app::documents::{
    CreateDocument, CreateReadyMadePage, DeleteDocument, DocumentQuery, FileLockChange,
    FinishDocumentUpload, StartDocumentUploadQuery,
};
use bb_app::files::SendPartQuery;
use bb_core::document::EntryKind;
use bb_testing::Failure;
use serde_json::json;

use super::actors::Project;
use super::examples::{Quirk, Request};
use super::examples_editing::NO_LOCK_TOKEN;
use super::examples_issues::an_issue;
use super::routes::Fixture;
use crate::sign_in_tests::http::Browser;
use crate::sign_in_tests::rig::Rig;

/// A change of documents needs its permission and the sight of the documents of the project
/// (*See documents*, ADR-0051, decision 7).
pub(super) const DOCUMENTS_ALSO_SEEN: [Quirk; 1] = [Quirk::AlsoNeeds(Permission::SeeDocuments)];

/// A link by hand of a page and an issue of the target project: the issue is nobody's own, so it
/// needs *Change documents* and the sight of the documents (ADR-0051, decision 8).
pub(super) const DOCUMENT_LINK: [Quirk; 2] = [
    Quirk::OnTheTargetProject(Permission::ChangeDocuments),
    Quirk::AlsoNeeds(Permission::SeeDocuments),
];

/// The finish of an upload of the documents names the actor's own upload, of the target project.
pub(super) const DOCUMENT_UPLOAD: [Quirk; 3] = [
    Quirk::AlsoNeeds(Permission::SeeDocuments),
    Quirk::AtTheTargetProject,
    Quirk::TheirOwn,
];

/// An ID that no upload has.
const NOBODYS_UPLOAD: &str = "5b0f6a3e-2d1c-4e8a-9f77-0a1b2c3d4e5f";

/// The words of the file the matrix uploads.
const THE_FILE: &[u8] = b"Added by the matrix.";

/// The address of the documents of the target project.
fn documents(fixture: &Fixture<'_>) -> String {
    format!(
        "/api/v1/projects/{}/documents",
        fixture.project(Project::Target)
    )
}

/// A new page of the target project, made by the administrator of the matrix: its address.
async fn a_page(fixture: &Fixture<'_>) -> Result<String, Failure> {
    Ok(fixture
        .rig()
        .api()
        .create_document(
            Rig::info(),
            CreateDocument {
                session_token: fixture.admin_session().to_owned(),
                project: fixture.project(Project::Target).to_string(),
                kind: EntryKind::Page,
                name: format!("Page {}", fixture.next_number()),
                folder: None,
                text: Some("Written by the matrix.".to_owned()),
                note: None,
                ready_made: None,
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value()
        .id
        .to_string())
}

/// A new file of the target project, uploaded by the administrator of the matrix: its address.
async fn a_file(fixture: &Fixture<'_>) -> Result<String, Failure> {
    let (api, session) = (fixture.rig().api(), fixture.admin_session().to_owned());
    let started = api
        .start_document_upload(
            Rig::info(),
            StartDocumentUploadQuery {
                session_token: session.clone(),
                project: fixture.project(Project::Target).to_string(),
                folder: None,
                document: None,
                name: format!("matrix-{}.txt", fixture.next_number()),
                size: THE_FILE.len() as u64,
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value();
    api.send_part(
        Rig::info(),
        SendPartQuery {
            session_token: session.clone(),
            upload: started.id,
            offset: 0,
            bytes: THE_FILE.to_vec(),
        },
    )
    .await
    .map_err(|error| error.to_string())?;
    Ok(api
        .finish_document_upload(
            Rig::info(),
            FinishDocumentUpload {
                session_token: session,
                upload: started.id,
                note: None,
                keep_locked: false,
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value()
        .id
        .to_string())
}

/// A new file of the target project that the administrator of the matrix locked for editing: its
/// address.
async fn a_locked_file(fixture: &Fixture<'_>) -> Result<String, Failure> {
    let file = a_file(fixture).await?;
    fixture
        .rig()
        .api()
        .lock_file(
            Rig::info(),
            FileLockChange {
                session_token: fixture.admin_session().to_owned(),
                project: fixture.project(Project::Target).to_string(),
                document: file.clone(),
                version: Some(bb_core::version::FIRST_VERSION),
            },
        )
        .await
        .map_err(|error| error.to_string())?;
    Ok(file)
}

/// An upload of the actor of a new file in the target project with all its bytes, if the actor
/// may start one; otherwise the ID of one that nobody started.
async fn own_upload(fixture: &Fixture<'_>, browser: &mut Browser) -> Result<String, Failure> {
    let started = browser
        .send(
            "POST",
            &format!("{}/uploads", documents(fixture)),
            Some(json!({
                "name": format!("matrix-{}.txt", fixture.next_number()),
                "size": THE_FILE.len(),
            })),
        )
        .await?;
    let Some(upload) = started.body["id"].as_str().map(str::to_owned) else {
        return Ok(NOBODYS_UPLOAD.to_owned());
    };
    browser
        .send_bytes(
            "PUT",
            &format!("/api/v1/uploads/{upload}?offset=0"),
            THE_FILE.to_vec(),
        )
        .await?;
    Ok(upload)
}

/// The signed link of a file of the target project: the actor's own, if they may read the file,
/// else the administrator's, which opens nothing for anybody else.
async fn a_link(fixture: &Fixture<'_>, browser: &mut Browser) -> Result<String, Failure> {
    let file = a_file(fixture).await?;
    let own = browser
        .send("GET", &format!("{}/{file}", documents(fixture)), None)
        .await?;
    if let Some(link) = own.body["file"]["download_url"].as_str() {
        return Ok(link.to_owned());
    }
    let seen = fixture
        .rig()
        .api()
        .document(
            Rig::info(),
            DocumentQuery {
                session_token: fixture.admin_session().to_owned(),
                project: fixture.project(Project::Target).to_string(),
                entry: file,
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value();
    let link = seen
        .file
        .ok_or("the matrix file has no file")?
        .download_link;
    Ok(format!("{}/document-files/{link}", bb_api::VERSION_PATH))
}

/// The request of a route of documents, if the operation is one.
pub(super) async fn document_request(
    fixture: &Fixture<'_>,
    operation: &str,
    browser: &mut Browser,
) -> Result<Option<Request>, Failure> {
    let documents = documents(fixture);
    Ok(Some(match operation {
        "listDocuments" => ("GET", documents, None),
        "createDocument" => (
            "POST",
            documents,
            Some(json!({"kind": "folder", "name": format!("Folder {}", fixture.next_number())})),
        ),
        "getDocument" => (
            "GET",
            format!("{documents}/{}", a_page(fixture).await?),
            None,
        ),
        "listDocumentsTrash" => ("GET", format!("{documents}/trash"), None),
        "listDocumentVersions" => (
            "GET",
            format!("{documents}/{}/versions", a_page(fixture).await?),
            None,
        ),
        "changeDocument" => (
            "PATCH",
            format!("{documents}/{}", a_page(fixture).await?),
            Some(json!({"version": 1, "name": format!("Renamed {}", fixture.next_number())})),
        ),
        "savePage" => (
            "PUT",
            format!("{documents}/{}/page", a_page(fixture).await?),
            Some(json!({"version": 1, "lock_token": NO_LOCK_TOKEN, "text": "Typed by the matrix"})),
        ),
        "deleteDocument" => (
            "DELETE",
            format!("{documents}/{}", a_page(fixture).await?),
            None,
        ),
        "restoreDocument" => {
            let page = a_page(fixture).await?;
            fixture
                .rig()
                .api()
                .delete_document(
                    Rig::info(),
                    DeleteDocument {
                        session_token: fixture.admin_session().to_owned(),
                        project: fixture.project(Project::Target).to_string(),
                        entry: page.clone(),
                    },
                )
                .await
                .map_err(|error| error.to_string())?;
            ("POST", format!("{documents}/{page}/restore"), None)
        }
        "restrictDocument" => (
            "PUT",
            format!("{documents}/{}/restriction", a_page(fixture).await?),
            Some(json!({"version": 1, "groups": []})),
        ),
        "startDocumentUpload" => (
            "POST",
            format!("{documents}/uploads"),
            Some(json!({"name": "matrix.txt", "size": 10})),
        ),
        "finishDocumentUpload" => (
            "POST",
            format!(
                "/api/v1/document-uploads/{}/finish",
                own_upload(fixture, browser).await?
            ),
            Some(json!({})),
        ),
        "downloadDocumentFile" => ("GET", a_link(fixture, browser).await?, None),
        _ => return link_request(fixture, operation).await,
    }))
}

/// The request of a route of the links, follows and ready-made pages of documents, if the
/// operation is one.
async fn link_request(fixture: &Fixture<'_>, operation: &str) -> Result<Option<Request>, Failure> {
    let documents = documents(fixture);
    Ok(Some(match operation {
        "listDocumentIssues" => (
            "GET",
            format!("{documents}/{}/issues", a_page(fixture).await?),
            None,
        ),
        "listIssueDocuments" => (
            "GET",
            format!("/api/v1/issues/{}/documents", an_issue(fixture).await?),
            None,
        ),
        "linkDocumentIssue" | "unlinkDocumentIssue" => (
            if operation == "linkDocumentIssue" {
                "PUT"
            } else {
                "DELETE"
            },
            format!(
                "{documents}/{}/issues/{}",
                a_page(fixture).await?,
                an_issue(fixture).await?
            ),
            None,
        ),
        "followDocument" | "unfollowDocument" => (
            if operation == "followDocument" {
                "PUT"
            } else {
                "DELETE"
            },
            format!("{documents}/{}/follow", a_page(fixture).await?),
            None,
        ),
        "listReadyMadePages" => ("GET", READY_MADE.to_owned(), None),
        "createReadyMadePage" => (
            "POST",
            READY_MADE.to_owned(),
            Some(json!({"name": format!("Ready-made {}", fixture.next_number())})),
        ),
        "getReadyMadePage" => (
            "GET",
            format!("{READY_MADE}/{}", a_ready_made_page(fixture).await?),
            None,
        ),
        "changeReadyMadePage" => (
            "PATCH",
            format!("{READY_MADE}/{}", a_ready_made_page(fixture).await?),
            Some(json!({"version": 1, "name": format!("Renamed {}", fixture.next_number())})),
        ),
        "saveReadyMadePage" => (
            "PUT",
            format!("{READY_MADE}/{}/text", a_ready_made_page(fixture).await?),
            Some(json!({"version": 1, "lock_token": NO_LOCK_TOKEN, "text": "Typed by the matrix"})),
        ),
        "deleteReadyMadePage" => (
            "DELETE",
            format!(
                "{READY_MADE}/{}?version=1",
                a_ready_made_page(fixture).await?
            ),
            None,
        ),
        _ => return version_request(fixture, operation).await,
    }))
}

/// The request of a route of the versions or the lock of a document, if the operation is one.
async fn version_request(
    fixture: &Fixture<'_>,
    operation: &str,
) -> Result<Option<Request>, Failure> {
    let documents = documents(fixture);
    Ok(Some(match operation {
        "compareDocumentVersions" => (
            "GET",
            format!("{documents}/{}/compare?from=1&to=1", a_page(fixture).await?),
            None,
        ),
        "restoreDocumentVersion" => (
            "POST",
            format!("{documents}/{}/versions/1/restore", a_file(fixture).await?),
            Some(json!({"version": 1})),
        ),
        // The newest version is never deleted: a person who may gets that answer.
        "deleteDocumentVersion" => (
            "DELETE",
            format!("{documents}/{}/versions/1", a_page(fixture).await?),
            None,
        ),
        "lockDocumentFile" => (
            "POST",
            format!("{documents}/{}/lock", a_file(fixture).await?),
            Some(json!({"version": 1})),
        ),
        "unlockDocumentFile" => (
            "DELETE",
            format!("{documents}/{}/lock", a_locked_file(fixture).await?),
            None,
        ),
        "askToFinishDocumentFile" => (
            "POST",
            format!(
                "{documents}/{}/lock/ask-to-finish",
                a_locked_file(fixture).await?
            ),
            None,
        ),
        _ => return Ok(None),
    }))
}

/// The address of the ready-made pages.
const READY_MADE: &str = "/api/v1/ready-made-pages";

/// A new ready-made page, made by the administrator of the matrix: its ID.
async fn a_ready_made_page(fixture: &Fixture<'_>) -> Result<String, Failure> {
    Ok(fixture
        .rig()
        .api()
        .create_ready_made_page(
            Rig::info(),
            CreateReadyMadePage {
                session_token: fixture.admin_session().to_owned(),
                name: format!("Matrix page {}", fixture.next_number()),
                text: None,
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value()
        .id
        .to_string())
}

#[test]
fn doc_03_every_document_route_needs_its_permission() -> Result<(), Failure> {
    use bb_api::permissions::{Declared, rows};
    use bb_api_words::sec_matrix::{ALLOWED, RECORD_PATH};
    use bb_policy::{Permission, StartingRole, Topic};

    // The record of the matrix, which `sec_01_every_route…` holds to what both databases answered.
    let record = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(RECORD_PATH),
    )?;
    let routes: Vec<(&str, Permission)> = rows()
        .filter_map(|row| match row.needs {
            Declared::Permission(permission) if permission.topic() == Topic::Documents => {
                Some((row.id, permission))
            }
            _ => None,
        })
        .collect();
    assert!(routes.len() >= 17, "the routes of documents: {routes:?}");
    for (operation, permission) in routes {
        let line = record
            .lines()
            .find(|line| line.starts_with(&format!("route {operation} ")))
            .ok_or_else(|| format!("{operation} is not in the record of the matrix"))?;
        for role in StartingRole::ALL {
            let held = role.permissions();
            let may = held.contains(&permission) && held.contains(&Permission::SeeDocuments);
            let answer = line
                .split_whitespace()
                .find_map(|pair| pair.strip_prefix(&format!("role-{}=", role.code())))
                .ok_or_else(|| format!("{operation}: no answer for {role:?}"))?;
            assert_eq!(answer == ALLOWED, may, "{operation} as {role:?}: {answer}");
        }
    }
    Ok(())
}
