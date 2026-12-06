//! Migration 81: the text index holds the names of folders and documents, the newest version of
//! each page and the text inside the newest version of PDF and plain-text files (DOC-05, ADR-0016,
//! amendment 2026-12-04).
//!
//! A row of the index was the text of an issue; now it is the text of an issue, a folder, a
//! document or a stored content, so its issue may be empty and it gets a folder, a document and a
//! content. The text inside a file is a row of its content, once however many documents point to
//! it, and goes with the text read from it. SQLite cannot let a
//! column go of `NOT NULL`, and the index is made again from the stored texts anyway, so the table
//! is dropped and made again on both databases, with what each adds of its own: the FTS5 table and
//! its triggers (SQLite, as migration 25 made them), the vector of the words and its index, and the
//! setting that keeps its empty pages (PostgreSQL, migrations 25 and 73). The statements are the
//! ones of those migrations, not copies.
//!
//! The text inside a file is read once for each stored content by the child process of the
//! previews (`documents.read-text`) and kept in `file_text`, so a rebuild of the index reads no file.
//!
//! Last, the place of the reader of the outbox gets the mark that the index has to be made again
//! (`REBUILD_WANTED`, as migration 25 did): at the next start the server makes the rows of every
//! issue, folder and document from the stored texts. The number of this migration is the number
//! tools compare their marker with (`RULE_MIGRATION`).

use bb_core::text_index::{CONSUMER, REBUILD_WANTED};
use sea_query::{
    ColumnDef, Expr, ExprTrait as _, ForeignKey, ForeignKeyAction, Index, Query, Table,
};

use super::m0022_text_index::{DROP_FTS, FTS_TRIGGERS, TSVECTOR_INDEX};
use super::m0025_text_in_nfc::{FTS_TABLE, TSVECTOR_COLUMN};
use super::m0073_text_index_keeps_its_pages::KEEP_PAGES;
use super::{Step, id_column};
use crate::db::FixedSql;
use crate::schema::{
    DocumentRow, FileTextRow, FolderRow, IssueRow, OutboxPosition, StoredFileRow, TextIndexRow,
};

/// The table of the index goes, with what follows it (SQLite: the triggers go with the table).
const DROP_TABLE: &str = "DROP TABLE text_index";

/// The index of the texts of one owner (issue, folder or document): one row for each text.
fn one_row_for_each_text(name: &str, owner: TextIndexRow) -> Step {
    Step::Index(
        Index::create()
            .name(name)
            .table(TextIndexRow::Table)
            .col(owner)
            .col(TextIndexRow::Source)
            .col(TextIndexRow::SourceRef)
            .unique()
            .to_owned(),
    )
}

/// The table of the index, made again.
fn text_index() -> Vec<Step> {
    vec![
        Step::Sql(FixedSql {
            sqlite: DROP_FTS.into_iter().chain([DROP_TABLE]).collect(),
            postgres: vec![DROP_TABLE],
        }),
        Step::Table(
            Table::create()
                .table(TextIndexRow::Table)
                .col(
                    ColumnDef::new(TextIndexRow::Id)
                        .big_integer()
                        .not_null()
                        .auto_increment()
                        .primary_key(),
                )
                .col(ColumnDef::new(TextIndexRow::Issue).blob())
                .col(ColumnDef::new(TextIndexRow::Folder).blob())
                .col(ColumnDef::new(TextIndexRow::Document).blob())
                .col(ColumnDef::new(TextIndexRow::Content).blob())
                .col(ColumnDef::new(TextIndexRow::Source).text().not_null())
                .col(id_column(TextIndexRow::SourceRef))
                .col(ColumnDef::new(TextIndexRow::Words).text().not_null())
                .foreign_key(
                    ForeignKey::create()
                        .from(TextIndexRow::Table, TextIndexRow::Issue)
                        .to(IssueRow::Table, IssueRow::Id),
                )
                .foreign_key(
                    ForeignKey::create()
                        .from(TextIndexRow::Table, TextIndexRow::Folder)
                        .to(FolderRow::Table, FolderRow::Id),
                )
                .foreign_key(
                    ForeignKey::create()
                        .from(TextIndexRow::Table, TextIndexRow::Document)
                        .to(DocumentRow::Table, DocumentRow::Id),
                )
                .foreign_key(
                    ForeignKey::create()
                        .from(TextIndexRow::Table, TextIndexRow::Content)
                        .to(FileTextRow::Table, FileTextRow::Hash)
                        .on_delete(ForeignKeyAction::Cascade),
                )
                .to_owned(),
        ),
        one_row_for_each_text("text_index_by_text", TextIndexRow::Issue),
        one_row_for_each_text("text_index_by_folder_text", TextIndexRow::Folder),
        one_row_for_each_text("text_index_by_document_text", TextIndexRow::Document),
        one_row_for_each_text("text_index_by_content_text", TextIndexRow::Content),
        Step::Sql(FixedSql {
            sqlite: [FTS_TABLE].into_iter().chain(FTS_TRIGGERS).collect(),
            postgres: vec![TSVECTOR_COLUMN, TSVECTOR_INDEX, KEEP_PAGES],
        }),
    ]
}

/// The text inside each stored content, gone with its file.
fn file_text() -> Step {
    Step::Table(
        Table::create()
            .table(FileTextRow::Table)
            .col(
                ColumnDef::new(FileTextRow::Hash)
                    .blob()
                    .not_null()
                    .primary_key(),
            )
            .col(ColumnDef::new(FileTextRow::Text).text())
            .col(ColumnDef::new(FileTextRow::ReadAt).big_integer().not_null())
            .foreign_key(
                ForeignKey::create()
                    .from(FileTextRow::Table, FileTextRow::Hash)
                    .to(StoredFileRow::Table, StoredFileRow::Hash)
                    .on_delete(ForeignKeyAction::Cascade),
            )
            .to_owned(),
    )
}

pub(super) fn steps() -> Vec<Step> {
    // The text of files first: the rows of a content point to it.
    let mut steps = vec![file_text()];
    steps.extend(text_index());
    steps.push(Step::Update(
        Query::update()
            .table(OutboxPosition::Table)
            .value(OutboxPosition::Position, REBUILD_WANTED)
            .and_where(Expr::col(OutboxPosition::Consumer).eq(CONSUMER))
            .to_owned(),
    ));
    steps
}

#[cfg(test)]
mod tests {
    use bb_core::text_index::{CONSUMER, REBUILD_WANTED, RULE_MIGRATION};
    use bb_testing::{TestResult, each_database};
    use sea_query::Query;

    use super::super::Database;
    use crate::events::{consumer_name, outbox_move};
    use crate::schema::{FileTextRow, TextIndexRow};
    use crate::test_support::at;

    /// The number of this migration.
    const VERSION: i64 = 81;

    /// How many rows a table has.
    async fn rows_of(
        database: &Database,
        table: impl sea_query::Iden + 'static,
    ) -> Result<usize, bb_testing::Failure> {
        let mut select = Query::select();
        select.expr(sea_query::Expr::val(1)).from(table);
        Ok(database.fetch_all(&select).await?.len())
    }

    // The index is made again at the next start, and the text of files starts empty: the reader of
    // the outbox gets the mark of the rebuild, whatever place it had.
    #[tokio::test]
    async fn doc_05_migration_81_asks_for_the_index_again_with_room_for_documents() -> TestResult {
        each_database("migration_81_document_texts", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(VERSION - 4, at(0)).await?;
            let consumer = consumer_name(CONSUMER)?;
            // The reader has read some of the outbox, as on a server that ran.
            let mut transaction = database.begin().await?;
            outbox_move(&mut transaction, &consumer, 0, at(0)).await?;
            transaction.commit().await?;
            assert_ne!(database.outbox_position(&consumer).await?, REBUILD_WANTED);
            let applied = database.migrate_until(VERSION, at(1)).await?;
            assert_eq!(applied.last(), Some(&VERSION));
            assert_eq!(RULE_MIGRATION, VERSION);
            assert_eq!(database.outbox_position(&consumer).await?, REBUILD_WANTED);
            assert_eq!(rows_of(&database, TextIndexRow::Table).await?, 0);
            assert_eq!(rows_of(&database, FileTextRow::Table).await?, 0);
            Ok(())
        })
        .await
    }
}
