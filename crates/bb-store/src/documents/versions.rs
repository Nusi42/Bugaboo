//! The versions of a document by their number, and *Delete this version* (ADR-0051, decision 4):
//! the version goes with what tells of it, and what only it held goes out of the members a version
//! writes in the history of its document.

use bb_core::document::{DocumentVersion, held_only_by, version_members};
use bb_core::event::RecordKind;
use bb_core::id::DocumentId;
use sea_query::{Expr, ExprTrait as _, Query};

use super::{read_version, version_select};
use crate::auth::AuthStorage;
use crate::db::{StoredId as _, Transaction};
use crate::error::StoreError;
use crate::keeping::trash_records::delete_version_traces;
use crate::person_data::rewrite::forget_values_about;
use crate::schema::DocumentVersionRow;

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
