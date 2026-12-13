//! A document with its versions and its file lock as the database holds it, also one in the trash:
//! what the check after a run of ten people on pages and files compares with what they kept
//! (TEST-CONCURRENT, architecture §11 "Ten people on documents").

use bb_app::documents::DocumentStore as _;
use bb_core::document::{Document, DocumentVersion, FileLock};
use bb_core::id::DocumentId;
use sea_query::{Expr, ExprTrait as _, Order};

use super::versions::{read_version, version_select};
use crate::auth::AuthStorage;
use crate::db::{Database, Reader as _, StoredId as _};
use crate::error::StoreError;
use crate::schema::DocumentVersionRow;

/// A document as a check reads it.
#[derive(Clone, Debug)]
pub struct StoredDocument {
    /// The row of the document, also when it is in the trash.
    pub document: Document,
    /// Its versions, the oldest first.
    pub versions: Vec<DocumentVersion>,
    /// The lock on it, when it is a file somebody locked.
    pub lock: Option<FileLock>,
}

impl Database {
    /// A document with its versions, the oldest first, and its file lock.
    ///
    /// # Errors
    /// Fails when the database fails or a row is unreadable.
    pub async fn stored_document(
        &self,
        id: DocumentId,
    ) -> Result<Option<StoredDocument>, StoreError> {
        let mut transaction = self.begin().await?;
        let Some(document) = AuthStorage::document_by_id_in(&mut transaction, id).await? else {
            return Ok(None);
        };
        let lock = AuthStorage::file_lock_in(&mut transaction, id).await?;
        transaction.commit().await?;
        let mut select = version_select();
        select
            .and_where(Expr::col(DocumentVersionRow::Document).eq(id.stored()))
            .order_by(DocumentVersionRow::RecordVersion, Order::Asc);
        let versions = (&mut &*self)
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_version)
            .collect::<Result<_, _>>()?;
        Ok(Some(StoredDocument {
            document,
            versions,
            lock,
        }))
    }
}
