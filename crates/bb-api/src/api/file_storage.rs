//! The file storage of the server (ATT-06, ADR-0052 decision 10) below `/api/v1/admin/file-storage`:
//! which store holds the files, and *Check now*. Both need the permission *Change organization
//! settings*. Nothing here changes a store, and no answer names an address of one.

use axum::extract::State;
use axum::response::Response;
use bb_app::files::{FileStorageQuery, FileStorageView, StorageCheck};
use bb_core::files::FileStoreKind;
use bb_policy::Masked;
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::auth::{
    AuthHandle, ForbiddenAnswer, Info, NotSignedInAnswer, Session, answer_authorized,
};
use crate::errors::ApiError;

/// The file storage of the server.
#[derive(Serialize, ToSchema)]
pub(crate) struct FileStorageBody {
    /// Which store holds the files.
    store: FileStoreKind,
}

impl Masked for FileStorageBody {}

impl From<&FileStorageView> for FileStorageBody {
    fn from(view: &FileStorageView) -> Self {
        Self { store: view.store }
    }
}

/// What *Check now* found.
#[derive(Serialize, ToSchema)]
pub(crate) struct StorageCheckBody {
    /// Whether the store took a small object, gave it back whole and deleted it again; why not is
    /// in the server log.
    works: bool,
}

impl Masked for StorageCheckBody {}

impl From<&StorageCheck> for StorageCheckBody {
    fn from(check: &StorageCheck) -> Self {
        Self { works: check.works }
    }
}

/// Which store holds the files.
#[utoipa::path(
    get,
    path = "/api/v1/admin/file-storage",
    operation_id = "getFileStorage",
    tag = "admin",
    responses((status = 200, description = "The file storage.", body = FileStorageBody), NotSignedInAnswer, ForbiddenAnswer)
)]
async fn get_file_storage(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
) -> Result<Response, ApiError> {
    let view = auth
        .api()?
        .file_storage(info, FileStorageQuery { session_token })
        .await?;
    answer_authorized(&view.map(|view| FileStorageBody::from(&view)))
}

/// *Check now*: writes, reads and deletes a small object in the store. Changes nothing else.
#[utoipa::path(
    post,
    path = "/api/v1/admin/file-storage/check-now",
    operation_id = "checkFileStorage",
    tag = "admin",
    responses((status = 200, description = "Whether the store works.", body = StorageCheckBody), NotSignedInAnswer, ForbiddenAnswer)
)]
async fn check_now(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
) -> Result<Response, ApiError> {
    let checked = auth
        .api()?
        .check_file_storage(info, FileStorageQuery { session_token })
        .await?;
    answer_authorized(&checked.map(|check| StorageCheckBody::from(&check)))
}

/// The routes of the file storage.
pub(crate) fn routes<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_file_storage))
        .routes(routes!(check_now))
}
