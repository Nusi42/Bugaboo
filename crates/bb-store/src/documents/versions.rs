//! The versions of a document by their number, and *Delete this version* (ADR-0051, decision 4):
//! the version goes with what tells of it, and what only it held goes out of the members a version
//! writes in the history of its document.

use bb_core::document::{DocumentVersion, held_only_by, version_members};
use bb_core::event::RecordKind;
use bb_core::files::PreviewStatus;
use bb_core::id::{DocumentId, DocumentVersionId, UserId};
use bb_core::security_log::Digest;
use sea_query::{Expr, ExprTrait as _, Query, SelectStatement};

use crate::auth::AuthStorage;
use crate::db::{Row, StoredId as _, Transaction};
use crate::error::StoreError;
use crate::keeping::trash_records::delete_version_traces;
use crate::person_data::rewrite::forget_values_about;
use crate::schema::DocumentVersionRow;

pub(super) const VERSION_COLUMNS: [DocumentVersionRow; 11] = [
    DocumentVersionRow::Id,
    DocumentVersionRow::Document,
    DocumentVersionRow::RecordVersion,
    DocumentVersionRow::Author,
    DocumentVersionRow::SavedAt,
    DocumentVersionRow::Note,
    DocumentVersionRow::Text,
    DocumentVersionRow::File,
    DocumentVersionRow::FileName,
    DocumentVersionRow::Preview,
    DocumentVersionRow::Number,
];

pub(crate) fn version_select() -> SelectStatement {
    let mut select = Query::select();
    select
        .columns(VERSION_COLUMNS)
        .from(DocumentVersionRow::Table);
    select
}

pub(crate) fn read_version(row: &Row) -> Result<DocumentVersion, StoreError> {
    let file = row
        .get::<Option<Vec<u8>>>(DocumentVersionRow::File)?
        .map(|bytes| Digest::from_slice(&bytes).ok_or(StoreError::Corrupt("a file hash")))
        .transpose()?;
    Ok(DocumentVersion {
        id: row.id::<DocumentVersionId>(DocumentVersionRow::Id)?,
        document: row.id::<DocumentId>(DocumentVersionRow::Document)?,
        record_version: row.get(DocumentVersionRow::RecordVersion)?,
        author: row.id::<UserId>(DocumentVersionRow::Author)?,
        saved_at: row.time(DocumentVersionRow::SavedAt)?,
        note: row.get(DocumentVersionRow::Note)?,
        text: row.get(DocumentVersionRow::Text)?,
        file,
        file_name: row.get(DocumentVersionRow::FileName)?,
        preview: PreviewStatus::from_code(&row.get::<String>(DocumentVersionRow::Preview)?)
            .ok_or(StoreError::Corrupt("a preview state"))?,
        number: row.get(DocumentVersionRow::Number)?,
    })
}

/// The version of `document` with the number `number`.
pub(super) async fn numbered(
    transaction: &mut Transaction,
    document: DocumentId,
    number: i64,
) -> Result<Option<DocumentVersion>, StoreError> {
    let mut select = version_select();
    select
        .and_where(Expr::col(DocumentVersionRow::Document).eq(document.stored()))
        .and_where(Expr::col(DocumentVersionRow::Number).eq(number));
    transaction
        .fetch_optional(&select)
        .await?
        .as_ref()
        .map(read_version)
        .transpose()
}

/// Deletes `version` for good in the change that is open; `false` when it was not there.
pub(super) async fn delete(
    transaction: &mut Transaction,
    version: &DocumentVersion,
) -> Result<bool, StoreError> {
    let mut this = Query::select();
    this.expr(Expr::val(version.id.stored()));
    delete_version_traces(transaction, &this).await?;
    let mut delete = Query::delete();
    delete
        .from_table(DocumentVersionRow::Table)
        .and_where(Expr::col(DocumentVersionRow::Id).eq(version.id.stored()));
    if transaction.execute(&delete).await? == 0 {
        return Ok(false);
    }
    let mut staying = version_select();
    staying.and_where(Expr::col(DocumentVersionRow::Document).eq(version.document.stored()));
    let staying = transaction
        .fetch_all(&staying)
        .await?
        .iter()
        .map(read_version)
        .collect::<Result<Vec<_>, _>>()?;
    let name = <AuthStorage as bb_app::documents::DocumentStore>::document_by_id_in(
        transaction,
        version.document,
    )
    .await?
    .map(|document| document.name)
    .unwrap_or_default();
    let values: Vec<serde_json::Value> = held_only_by(version, &staying, &name)
        .into_iter()
        .map(serde_json::Value::String)
        .collect();
    let record = bb_core::event::EntityRef {
        kind: RecordKind::Document.into(),
        id: version.document.into(),
    };
    forget_values_about(transaction, &record, (&version_members::ALL, &values)).await?;
    Ok(true)
}
