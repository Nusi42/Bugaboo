//! The routes of the versions and file locks of a document (DOC-02, DOC-07, ADR-0051, decisions 4
//! and 10): *Compare* two versions, *Restore* one, *Delete this version*, and *Lock for editing*,
//! *Unlock* and *Ask … to finish* of a file. A version is named by its number among the versions of
//! its document.

use axum::extract::State;
use axum::response::Response;
use bb_app::documents::{
    CompareVersionsQuery, DeleteVersion, DocumentView, FileLockChange, RestoreVersion,
};
use bb_core::id::LockToken;
use bb_policy::Authorized;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::super::auth::{
    AuthHandle, ConflictAnswer, ForbiddenAnswer, Info, InvalidAnswer, NotFoundAnswer,
    NotSignedInAnswer, Session, answer_authorized, done,
};
use super::super::body_id;
use super::items::{
    CompareParams, DocumentItem, LockFileBody, RestoreVersionBody, VersionComparisonItem,
};
use crate::errors::{ApiError, ApiJson, ApiPath, ApiQuery};

/// The answer of one folder or document.
fn document_answer(view: Authorized<DocumentView>) -> Result<Response, ApiError> {
    answer_authorized(&view.map(|view| DocumentItem::from(&view)))
}

/// Two versions of a document side by side, by their numbers (*Compare*): the Markdown of each
/// version of a page, whose words the screen compares as *Show changes* does, and the file of each
/// version of a file with the signed links of the file and its preview. Needs *See documents*.
#[utoipa::path(
    get,
    path = "/api/v1/projects/{project}/documents/{document}/compare",
    operation_id = "compareDocumentVersions",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the document."),
        CompareParams
    ),
    responses((status = 200, description = "The two versions.", body = VersionComparisonItem), InvalidAnswer, NotSignedInAnswer, ForbiddenAnswer, NotFoundAnswer)
)]
async fn compare_document_versions(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
    ApiQuery(params): ApiQuery<CompareParams>,
) -> Result<Response, ApiError> {
    let compared = auth
        .api()?
        .compare_versions(
            info,
            CompareVersionsQuery {
                session_token,
                project,
                document,
                from: params.from,
                to: params.to,
            },
        )
        .await?;
    answer_authorized(&compared.map(|comparison| VersionComparisonItem::from(&comparison)))
}

/// Makes a new version of a document from an old one, with the change note *Restored from version
/// 5* (*Restore*): a page under its edit lock, as a save is; a file by the holder of its lock while
/// somebody holds one. Needs *See documents* and *Change documents*.
#[utoipa::path(
    post,
    path = "/api/v1/projects/{project}/documents/{document}/versions/{number}/restore",
    operation_id = "restoreDocumentVersion",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the document."),
        ("number" = i64, Path, description = "The number of the version to restore.")
    ),
    request_body = RestoreVersionBody,
    responses(
        (status = 200, description = "The document with its new version.", body = DocumentItem),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        ConflictAnswer
    )
)]
async fn restore_document_version(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document, number)): ApiPath<(String, String, i64)>,
    ApiJson(body): ApiJson<RestoreVersionBody>,
) -> Result<Response, ApiError> {
    let lock_token = body
        .lock_token
        .as_deref()
        .map(body_id::<LockToken>)
        .transpose()?;
    let restored = auth
        .api()?
        .restore_version(
            info,
            RestoreVersion {
                session_token,
                project,
                document,
                number,
                version: body.version,
                lock_token,
                keep_locked: body.keep_locked,
            },
        )
        .await?;
    document_answer(restored)
}

/// Deletes one older version of a document for good (*Delete this version*), with what it held in
/// the history of the document: never the newest, never one inside the keep period of the
/// project's documents. The security log names who and which document. Needs *See documents* and
/// *Manage versions*.
#[utoipa::path(
    delete,
    path = "/api/v1/projects/{project}/documents/{document}/versions/{number}",
    operation_id = "deleteDocumentVersion",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the document."),
        ("number" = i64, Path, description = "The number of the version to delete.")
    ),
    responses(
        (status = 200, description = "The document without the version.", body = DocumentItem),
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        ConflictAnswer
    )
)]
async fn delete_document_version(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document, number)): ApiPath<(String, String, i64)>,
) -> Result<Response, ApiError> {
    let deleted = auth
        .api()?
        .delete_version(
            info,
            DeleteVersion {
                session_token,
                project,
                document,
                number,
            },
        )
        .await?;
    document_answer(deleted)
}

/// Locks a file for editing while the person works on it outside Bugaboo (*Lock for editing*):
/// only they upload a new version, rename, move or delete it until they unlock it, upload a new
/// version, or 7 days have passed. Needs *See documents* and *Change documents*.
#[utoipa::path(
    post,
    path = "/api/v1/projects/{project}/documents/{document}/lock",
    operation_id = "lockDocumentFile",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the file.")
    ),
    request_body = LockFileBody,
    responses(
        (status = 200, description = "The file with its lock.", body = DocumentItem),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        ConflictAnswer
    )
)]
async fn lock_document_file(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
    ApiJson(body): ApiJson<LockFileBody>,
) -> Result<Response, ApiError> {
    let locked = auth
        .api()?
        .lock_file(
            info,
            FileLockChange {
                session_token,
                project,
                document,
                version: Some(body.version),
            },
        )
        .await?;
    document_answer(locked)
}

/// Ends the lock for editing of a file (*Unlock*): its holder may, and a person with *Delete
/// documents* may end somebody else's, who is then told; the security log records it. Needs *See
/// documents*.
#[utoipa::path(
    delete,
    path = "/api/v1/projects/{project}/documents/{document}/lock",
    operation_id = "unlockDocumentFile",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the file.")
    ),
    responses(
        (status = 200, description = "The file without its lock.", body = DocumentItem),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        ConflictAnswer
    )
)]
async fn unlock_document_file(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
) -> Result<Response, ApiError> {
    let unlocked = auth
        .api()?
        .unlock_file(
            info,
            FileLockChange {
                session_token,
                project,
                document,
                version: None,
            },
        )
        .await?;
    document_answer(unlocked)
}

/// Asks the holder of a file's lock to finish (*Ask … to finish*): they are told. Needs *See
/// documents* and *Change documents*.
#[utoipa::path(
    post,
    path = "/api/v1/projects/{project}/documents/{document}/lock/ask-to-finish",
    operation_id = "askToFinishDocumentFile",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the file.")
    ),
    responses(
        (status = 204, description = "The holder is asked."),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer
    )
)]
async fn ask_to_finish_document_file(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
) -> Result<Response, ApiError> {
    auth.api()?
        .ask_to_finish_file(
            info,
            FileLockChange {
                session_token,
                project,
                document,
                version: None,
            },
        )
        .await?;
    Ok(done())
}

/// The routes of the versions and file locks of documents.
pub(super) fn routes<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(compare_document_versions))
        .routes(routes!(restore_document_version))
        .routes(routes!(delete_document_version))
        .routes(routes!(lock_document_file, unlock_document_file))
        .routes(routes!(ask_to_finish_document_file))
}
