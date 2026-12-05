//! The page *File storage* (ATT-06, ADR-0052 decision 10): *Organization settings › System › File
//! storage*. It shows which store holds the files and offers *Check now*, which writes, reads and
//! deletes a small object. It changes no store: the store is a start-up setting, and the files are
//! moved by `bugaboo files move` with the server stopped. No address of the store is ever answered.

use bb_core::files::FileStoreKind;
use bb_policy::{Authorized, Masked, Permission, Place};

use crate::auth::{AppError, AuthStore, Ctx};

/// Read the file storage of the server, or check it (*Check now*).
pub struct FileStorageQuery {
    /// The secret of the session of the request.
    pub session_token: String,
}

/// The file storage as its page shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileStorageView {
    /// Which store holds the files.
    pub store: FileStoreKind,
}

impl Masked for FileStorageView {}

/// What *Check now* found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageCheck {
    /// Whether the store took a small object, gave it back whole and deleted it.
    pub works: bool,
}

impl Masked for StorageCheck {}

impl<S: AuthStore> Ctx<'_, S> {
    async fn require_system_settings(
        &self,
        session_token: &str,
    ) -> Result<Authorized<()>, AppError> {
        let actor = self.actor(session_token).await?;
        let access = self
            .require(
                &actor,
                Permission::ChangeOrganizationSettings,
                Place::Organization,
            )
            .await?;
        Ok(access.authorize(()))
    }
}

/// Reads which store holds the files.
///
/// # Errors
/// `access.forbidden` without *Change organization settings*.
pub async fn file_storage<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: FileStorageQuery,
) -> Result<Authorized<FileStorageView>, AppError> {
    let allowed = ctx.require_system_settings(&input.session_token).await?;
    Ok(allowed.map(|()| FileStorageView {
        store: ctx.files().store_kind(),
    }))
}

/// *Check now*: writes, reads and deletes a small object in the store. Its answer says only
/// whether that worked; why not is in the server log, which names no address or key either.
///
/// # Errors
/// `access.forbidden` without *Change organization settings*.
pub async fn check_file_storage<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: FileStorageQuery,
) -> Result<Authorized<StorageCheck>, AppError> {
    let allowed = ctx.require_system_settings(&input.session_token).await?;
    let works = match ctx.files().check_store().await {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(kind = ?error.kind(), "the check of the file storage failed");
            false
        }
    };
    Ok(allowed.map(|()| StorageCheck { works }))
}
