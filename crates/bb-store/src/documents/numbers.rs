//! The number of a new version of a document (ADR-0051, decision 4): one more than the highest
//! the document ever had, given inside the change that adds the version. The one place of the
//! documents that makes a number that counts up; it counts only the versions of one document, all
//! of which the reader of the document sees (ARCH-NO-COUNTERS, `tools/checks/counter-exemptions.toml`).

use bb_core::document::DocumentVersion;
use bb_core::id::DocumentId;
use sea_query::{Expr, ExprTrait as _, Query};

use crate::db::{StoredId as _, Transaction, to_micros};
use crate::error::StoreError;
use crate::schema::{Computed, DocumentVersionRow};

/// The number of the next version of `document`: one more than the highest it ever had.
async fn next_number(
    transaction: &mut Transaction,
    document: DocumentId,
) -> Result<i64, StoreError> {
    let mut select = Query::select();
    select
        .expr_as(Expr::col(DocumentVersionRow::Number).max(), Computed::Total)
        .from(DocumentVersionRow::Table)
        .and_where(Expr::col(DocumentVersionRow::Document).eq(document.stored()));
    let highest = match transaction.fetch_optional(&select).await? {
        Some(row) => row.get::<Option<i64>>(Computed::Total)?.unwrap_or(0),
        None => 0,
    };
    Ok(highest + 1)
}

/// Adds `version` with the next number of its document, in the change that is open.
pub(super) async fn insert_version(
    transaction: &mut Transaction,
    version: &DocumentVersion,
) -> Result<(), StoreError> {
    let number = next_number(transaction, version.document).await?;
    let mut insert = Query::insert();
    insert
        .into_table(DocumentVersionRow::Table)
        .columns(super::versions::VERSION_COLUMNS)
        .values([
            Expr::val(version.id.stored()),
            Expr::val(version.document.stored()),
            Expr::val(version.record_version),
            Expr::val(version.author.stored()),
            Expr::val(to_micros(version.saved_at)),
            Expr::val(version.note.as_deref()),
            Expr::val(version.text.as_deref()),
            Expr::val(version.file.map(|hash| hash.as_bytes().to_vec())),
            Expr::val(version.file_name.as_deref()),
            Expr::val(version.preview.code()),
            Expr::val(number),
        ])
        .map_err(|_| StoreError::Corrupt("a version of a document"))?;
    transaction.execute(&insert).await?;
    Ok(())
}
