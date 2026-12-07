//! The routes of the documents of a project below `/api/v1/projects/{project}/documents` (DOC-01,
//! DOC-02, DOC-07, DOC-08, ADR-0051): what a folder holds, one folder or document, its versions,
//! making a folder or a page, renaming and moving, saving a page under its edit lock, deleting into
//! the trash and restoring, restricting to chosen groups, and the start and finish of an upload of a
//! file; the downloads of the
//! files below `/api/v1/document-files/{file}`. A folder or a document is named by its random
//! address, the part of `/p/<project>/docs/<id>/<name>` that counts. API v1 grows by these routes
//! only (ARCH-API-FREEZE).

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse as _, Response};
use bb_app::documents::{
    ChangeDocument, CreateDocument, DeleteDocument, DocumentQuery, DocumentVersionsQuery,
    DocumentView, DocumentsPage, DocumentsQuery, FinishDocumentUpload, RestrictDocument, SavePage,
    StartDocumentUploadQuery, VersionPage,
};
use bb_app::files::DownloadQuery;
use bb_policy::Authorized;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::access_bodies::cursor_error;
use super::auth::{
    AuthHandle, ConflictAnswer, ForbiddenAnswer, Info, InvalidAnswer, NotFoundAnswer,
    NotSignedInAnswer, Session, answer, answer_authorized,
};
use super::body_id;
use super::files::{FileBytes, UploadItem, body_of, download_headers};
use crate::errors::{ApiError, ApiJson, ApiPath, ApiQuery};
use crate::lean::{ListParams, Listed, Page};

mod items;
mod search;

pub(crate) use search::routes as search_routes;
mod trash;
mod versions;

use items::{
    ChangeDocumentBody, DOCUMENTS_LIST, DocumentEntryItem, DocumentItem, DocumentVersionItem,
    ENTRY_FIELDS, FinishDocumentUploadBody, FolderParams, NewDocumentBody, RestrictBody,
    SavePageBody, StartDocumentUploadBody, VERSION_FIELDS, VERSIONS_LIST,
};

/// The answer of one folder or document.
fn document_answer(view: Authorized<DocumentView>) -> Result<Response, ApiError> {
    answer_authorized(&view.map(|view| DocumentItem::from(&view)))
}

/// What a folder of a project holds, or the top of its documents: the folders first, then the
/// pages and files, each by name. Nothing in the trash, and no count. Needs *See documents*.
#[utoipa::path(
    get,
    path = "/api/v1/projects/{project}/documents",
    operation_id = "listDocuments",
    tag = "documents",
    params(("project" = String, Path, description = "The ID or the short name of the project."), FolderParams, ListParams),
    responses((status = 200, description = "What the folder holds.", body = Page<DocumentEntryItem>), InvalidAnswer, NotSignedInAnswer, ForbiddenAnswer, NotFoundAnswer)
)]
async fn list_documents(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath(project): ApiPath<String>,
    ApiQuery(folder): ApiQuery<FolderParams>,
    ApiQuery(params): ApiQuery<ListParams>,
) -> Result<Response, ApiError> {
    let (cursor, bad_cursor) = params.start(DOCUMENTS_LIST);
    let page = auth
        .api()?
        .documents(
            info,
            DocumentsQuery {
                session_token,
                project,
                folder: folder.folder,
                cursor,
                limit: params.limit(),
            },
        )
        .await
        .map_err(cursor_error)?;
    bad_cursor?;
    let list = page.map(|page: DocumentsPage| Listed {
        items: page.items.iter().map(DocumentEntryItem::from).collect(),
        next: page.next_cursor,
    });
    let fields = params.fields_readable(&ENTRY_FIELDS, &list.hidden_properties())?;
    Ok(answer(Page::of_authorized(DOCUMENTS_LIST, &list, &fields)?))
}

/// Makes a folder or a page in a folder of the project or at its top. A page may start with a
/// text, its first version. Needs *See documents* and *Change documents*.
#[utoipa::path(
    post,
    path = "/api/v1/projects/{project}/documents",
    operation_id = "createDocument",
    tag = "documents",
    params(("project" = String, Path, description = "The ID or the short name of the project.")),
    request_body = NewDocumentBody,
    responses(
        (status = 200, description = "The folder or page.", body = DocumentItem),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        ConflictAnswer
    )
)]
async fn create_document(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath(project): ApiPath<String>,
    ApiJson(body): ApiJson<NewDocumentBody>,
) -> Result<Response, ApiError> {
    let made = auth
        .api()?
        .create_document(
            info,
            CreateDocument {
                session_token,
                project,
                kind: body.kind,
                name: body.name,
                folder: body.folder,
                text: body.text,
                note: body.note,
                ready_made: body.ready_made.as_deref().map(body_id).transpose()?,
            },
        )
        .await?;
    document_answer(made)
}

/// One folder or document of the project, also one in the trash: a page with its Markdown and its
/// HTML, a file with the signed links of its file and its preview. Needs *See documents*.
#[utoipa::path(
    get,
    path = "/api/v1/projects/{project}/documents/{document}",
    operation_id = "getDocument",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the folder or the document.")
    ),
    responses((status = 200, description = "The folder or document.", body = DocumentItem), NotSignedInAnswer, ForbiddenAnswer, NotFoundAnswer)
)]
async fn get_document(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
) -> Result<Response, ApiError> {
    let found = auth
        .api()?
        .document(
            info,
            DocumentQuery {
                session_token,
                project,
                entry: document,
            },
        )
        .await?;
    document_answer(found)
}

/// Renames a folder or a document, or moves it into another folder of the project or to its top.
/// Its address stays. Needs *See documents* and *Change documents*.
#[utoipa::path(
    patch,
    path = "/api/v1/projects/{project}/documents/{document}",
    operation_id = "changeDocument",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the folder or the document.")
    ),
    request_body = ChangeDocumentBody,
    responses(
        (status = 200, description = "The folder or document as it is now.", body = DocumentItem),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        ConflictAnswer
    )
)]
async fn change_document(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
    ApiJson(body): ApiJson<ChangeDocumentBody>,
) -> Result<Response, ApiError> {
    let changed = auth
        .api()?
        .change_document(
            info,
            ChangeDocument {
                session_token,
                project,
                entry: document,
                version: body.version,
                name: body.name,
                folder: body.folder,
                fields: body.fields,
            },
        )
        .await?;
    document_answer(changed)
}

/// Puts a folder with everything in it, or a document, into the trash (*Undo* takes it back).
/// Needs *See documents* and *Delete documents*.
#[utoipa::path(
    delete,
    path = "/api/v1/projects/{project}/documents/{document}",
    operation_id = "deleteDocument",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the folder or the document.")
    ),
    responses(
        (status = 200, description = "The folder or document, in the trash.", body = DocumentItem),
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        ConflictAnswer
    )
)]
async fn delete_document(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
) -> Result<Response, ApiError> {
    let deleted = auth
        .api()?
        .delete_document(
            info,
            DeleteDocument {
                session_token,
                project,
                entry: document,
            },
        )
        .await?;
    document_answer(deleted)
}

/// Takes a folder or a document that was deleted on its own out of the trash (*Undo*): a folder
/// comes back with what was deleted with it. Needs *See documents* and *Delete documents*.
#[utoipa::path(
    post,
    path = "/api/v1/projects/{project}/documents/{document}/restore",
    operation_id = "restoreDocument",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the folder or the document.")
    ),
    responses(
        (status = 200, description = "The folder or document, out of the trash.", body = DocumentItem),
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        ConflictAnswer
    )
)]
async fn restore_document(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
) -> Result<Response, ApiError> {
    let restored = auth
        .api()?
        .restore_document(
            info,
            DeleteDocument {
                session_token,
                project,
                entry: document,
            },
        )
        .await?;
    document_answer(restored)
}

/// Saves the text of a page under the edit lock the person holds, on the version they started
/// from: a new version with its change note. A refused save (the lock is gone, somebody took the
/// editing over, the text changed) keeps the text as the draft of the person. Needs *See
/// documents* and *Change documents*.
#[utoipa::path(
    put,
    path = "/api/v1/projects/{project}/documents/{document}/page",
    operation_id = "savePage",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the page.")
    ),
    request_body = SavePageBody,
    responses(
        (status = 200, description = "The page as it is now.", body = DocumentItem),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        ConflictAnswer
    )
)]
async fn save_page(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
    ApiJson(body): ApiJson<SavePageBody>,
) -> Result<Response, ApiError> {
    let lock_token = body_id(&body.lock_token)?;
    let saved = auth
        .api()?
        .save_page(
            info,
            SavePage {
                session_token,
                project,
                document,
                text: body.text,
                version: body.version,
                lock_token,
                note: body.note,
            },
        )
        .await?;
    document_answer(saved)
}

/// The versions of a document, newest first: each with its author, time and change note. Needs
/// *See documents*.
#[utoipa::path(
    get,
    path = "/api/v1/projects/{project}/documents/{document}/versions",
    operation_id = "listDocumentVersions",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the document."),
        ListParams
    ),
    responses((status = 200, description = "The versions.", body = Page<DocumentVersionItem>), InvalidAnswer, NotSignedInAnswer, ForbiddenAnswer, NotFoundAnswer)
)]
async fn list_document_versions(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, document)): ApiPath<(String, String)>,
    ApiQuery(params): ApiQuery<ListParams>,
) -> Result<Response, ApiError> {
    let (cursor, bad_cursor) = params.start(VERSIONS_LIST);
    let page = auth
        .api()?
        .document_versions(
            info,
            DocumentVersionsQuery {
                session_token,
                project,
                document,
                cursor,
                limit: params.limit(),
            },
        )
        .await
        .map_err(cursor_error)?;
    bad_cursor?;
    let list = page.map(|page: VersionPage| Listed {
        items: page.items.iter().map(DocumentVersionItem::from).collect(),
        next: page.next_cursor,
    });
    let fields = params.fields_readable(&VERSION_FIELDS, &list.hidden_properties())?;
    Ok(answer(Page::of_authorized(VERSIONS_LIST, &list, &fields)?))
}

/// Starts an upload of a new file into a folder of the project (or its top), or of a new version of
/// a file. The parts go to the routes every upload uses (`/api/v1/uploads/{upload}`). A file that
/// is too big for the project or of a type the organization never accepts is refused here. Needs
/// *See documents* and *Change documents*.
#[utoipa::path(
    post,
    path = "/api/v1/projects/{project}/documents/uploads",
    operation_id = "startDocumentUpload",
    tag = "documents",
    params(("project" = String, Path, description = "The ID or the short name of the project.")),
    request_body = StartDocumentUploadBody,
    responses(
        (status = 200, description = "The upload.", body = UploadItem),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        super::files::TooBigAnswer,
        super::files::BlockedAnswer
    )
)]
async fn start_document_upload(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath(project): ApiPath<String>,
    ApiJson(body): ApiJson<StartDocumentUploadBody>,
) -> Result<Response, ApiError> {
    let started = auth
        .api()?
        .start_document_upload(
            info,
            StartDocumentUploadQuery {
                session_token,
                project,
                folder: body.folder,
                document: body.document,
                name: body.name,
                size: body.size,
            },
        )
        .await?;
    answer_authorized(&started.map(|upload| UploadItem::from(&upload)))
}

/// Finishes an upload of the documents: the whole file is read once and judged, and it becomes a
/// new file in its folder or a new version of its file. Needs *See documents* and *Change
/// documents*.
#[utoipa::path(
    post,
    path = "/api/v1/document-uploads/{upload}/finish",
    operation_id = "finishDocumentUpload",
    tag = "documents",
    params(("upload" = String, Path, description = "The ID of the upload.")),
    request_body = FinishDocumentUploadBody,
    responses(
        (status = 200, description = "The file.", body = DocumentItem),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        ConflictAnswer,
        super::files::TooBigAnswer,
        super::files::BlockedAnswer
    )
)]
async fn finish_document_upload(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath(upload): ApiPath<String>,
    ApiJson(body): ApiJson<FinishDocumentUploadBody>,
) -> Result<Response, ApiError> {
    let upload = super::path_id(&upload)?;
    let finished = auth
        .api()?
        .finish_document_upload(
            info,
            FinishDocumentUpload {
                session_token,
                upload,
                note: body.note,
                keep_locked: body.keep_locked,
            },
        )
        .await?;
    document_answer(finished)
}

/// Restricts a folder or a document to chosen groups: only the people in one of them, among those
/// who see the project's documents, see it and what is inside. Inside a restricted folder only
/// groups of every restricted folder above may be chosen. No groups takes the restriction away.
/// Needs *See documents* and *Decide who has which role*, and sight of it.
#[utoipa::path(
    put,
    path = "/api/v1/projects/{project}/documents/{document}/restriction",
    operation_id = "restrictDocument",
    tag = "documents",
    params(
        ("project" = String, Path, description = "The ID or the short name of the project."),
        ("document" = String, Path, description = "The address of the folder or the document.")
    ),
    request_body = RestrictBody,
    responses(
        (status = 200, description = "The folder or document with its restriction.", body = DocumentItem),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer,
        ConflictAnswer
    )
)]
async fn restrict_document(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath((project, entry)): ApiPath<(String, String)>,
    ApiJson(body): ApiJson<RestrictBody>,
) -> Result<Response, ApiError> {
    let groups = super::body_ids(&body.groups)?;
    let restricted = auth
        .api()?
        .restrict_document(
            info,
            RestrictDocument {
                session_token,
                project,
                entry,
                version: body.version,
                groups,
                kept_from_ai: body.kept_from_ai,
            },
        )
        .await?;
    document_answer(restricted)
}

/// Downloads a file of the documents, or shows its preview, through a signed link: one made for
/// this person, good for five minutes. The use case judges again that the person sees the
/// documents of the project and that the document is not in the trash, so a link kept after access
/// ended opens nothing. Sent as the downloads of attachments are.
#[utoipa::path(
    get,
    path = "/api/v1/document-files/{file}",
    operation_id = "downloadDocumentFile",
    tag = "documents",
    params(("file" = String, Path, description = "The signed address of a file, as a file document gives it.")),
    responses(
        (status = 200, description = "The bytes of the file, or the PNG of its preview.", content_type = "application/octet-stream", body = FileBytes),
        NotSignedInAnswer,
        NotFoundAnswer
    )
)]
async fn download_document_file(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath(file): ApiPath<String>,
) -> Result<Response, ApiError> {
    let file = auth
        .api()?
        .download_document_file(
            info,
            DownloadQuery {
                session_token,
                link: file,
            },
        )
        .await?;
    let headers = download_headers(&file.name, &file.media_type, file.body.size);
    Ok((StatusCode::OK, headers, body_of(file.body)).into_response())
}

/// The routes of the documents.
pub(crate) fn routes<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(list_documents, create_document))
        .routes(routes!(get_document, change_document, delete_document))
        .routes(routes!(restore_document))
        .routes(routes!(restrict_document))
        .routes(routes!(save_page))
        .routes(routes!(list_document_versions))
        .routes(routes!(start_document_upload))
        .routes(routes!(finish_document_upload))
        .routes(routes!(download_document_file))
        .merge(trash::routes())
        .merge(versions::routes())
}
