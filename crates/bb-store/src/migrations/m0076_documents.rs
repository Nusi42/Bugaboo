//! Migration 76: the documents of a project (DOC-01, DOC-02, DOC-08, ADR-0051).
//!
//! Three tables. The folders, each in one project and at most one parent folder; the documents, a
//! page or a file, each in one folder or at the top; and the versions of the documents, each the
//! Markdown of a page or the stored file of a file with its author, time and change note. A folder
//! and a document each have their random address, unique in their project (an index each; that a
//! folder and a document of one project never share one is judged inside the change that makes
//! them). The people who made, changed and wrote them are kept with no reference (PRIV-04), and each
//! such column has an index, which the walk of a person's data asks (ADR-0044). A version of a file
//! points to its stored file, as an attachment does, so the clean-up keeps the file while one does.
//!
//! An upload in parts may now be for the documents of a project (ADR-0032, amendment 2026-12-04):
//! the upload gets the project, the folder and the document it is for, and its issue may be empty.
//! PostgreSQL lets the column go of `NOT NULL`; SQLite cannot change a column, so the table is made
//! again under another name with the same columns, the rows are copied, the old table goes and the
//! new one takes its name and its indexes (as migration 60 did).
//!
//! Last, a server whose starting roles were made already gets a row that each of the four
//! permissions of documents is due (ADR-0025, amendment 2026-12-04), given by the use case of the
//! starting roles at the next start, like *Manage releases* (migration 65). The keys are written
//! out here, not read from the program, so the migration stays what it was.

use sea_query::{ColumnDef, Expr, ForeignKey, Index, Query, Table};

use super::{Step, id_column};
use crate::db::FixedSql;
use crate::schema::{
    DocumentRow, DocumentVersionRow, FolderRow, StartingPermissionDueRow, StartingRolesMadeRow,
    StoredFileRow, UploadRow,
};

/// The keys of the four permissions of documents, as they are stored.
const DUE_PERMISSIONS: [&str; 4] = [
    "see-documents",
    "change-documents",
    "delete-documents",
    "manage-versions",
];

/// An index of `table` on `columns`, named `name`.
fn index<T>(name: &str, table: T, columns: &[T]) -> Step
where
    T: sea_query::Iden + Copy + 'static,
{
    let mut index = Index::create();
    index.name(name).table(table);
    for column in columns {
        index.col(*column);
    }
    Step::Index(index.to_owned())
}

/// The unique index of the addresses of a project, of `table`.
fn address_index<T>(name: &str, table: T, project: T, address: T) -> Step
where
    T: sea_query::Iden + Copy + 'static,
{
    Step::Index(
        Index::create()
            .name(name)
            .table(table)
            .col(project)
            .col(address)
            .unique()
            .to_owned(),
    )
}

fn folders() -> Vec<Step> {
    let moment = |column: FolderRow| ColumnDef::new(column).big_integer().not_null().to_owned();
    vec![
        Step::Table(
            Table::create()
                .table(FolderRow::Table)
                .col(id_column(FolderRow::Id).primary_key())
                .col(ColumnDef::new(FolderRow::Address).text().not_null())
                .col(id_column(FolderRow::Project))
                .col(ColumnDef::new(FolderRow::Parent).blob())
                .col(ColumnDef::new(FolderRow::Name).text().not_null())
                .col(id_column(FolderRow::MadeBy))
                .col(moment(FolderRow::MadeAt))
                .col(id_column(FolderRow::ChangedBy))
                .col(moment(FolderRow::ChangedAt))
                .col(ColumnDef::new(FolderRow::DeletedAt).big_integer())
                .col(ColumnDef::new(FolderRow::DeletedWith).blob())
                .col(ColumnDef::new(FolderRow::Version).big_integer().not_null())
                .to_owned(),
        ),
        address_index(
            "document_folder_by_address",
            FolderRow::Table,
            FolderRow::Project,
            FolderRow::Address,
        ),
        index(
            "document_folder_by_parent",
            FolderRow::Table,
            &[FolderRow::Project, FolderRow::Parent],
        ),
        index(
            "document_folder_by_maker",
            FolderRow::Table,
            &[FolderRow::MadeBy],
        ),
        index(
            "document_folder_by_changer",
            FolderRow::Table,
            &[FolderRow::ChangedBy],
        ),
    ]
}

fn documents() -> Vec<Step> {
    let moment = |column: DocumentRow| ColumnDef::new(column).big_integer().not_null().to_owned();
    vec![
        Step::Table(
            Table::create()
                .table(DocumentRow::Table)
                .col(id_column(DocumentRow::Id).primary_key())
                .col(ColumnDef::new(DocumentRow::Address).text().not_null())
                .col(id_column(DocumentRow::Project))
                .col(ColumnDef::new(DocumentRow::Folder).blob())
                .col(ColumnDef::new(DocumentRow::Kind).text().not_null())
                .col(ColumnDef::new(DocumentRow::Name).text().not_null())
                .col(id_column(DocumentRow::MadeBy))
                .col(moment(DocumentRow::MadeAt))
                .col(id_column(DocumentRow::ChangedBy))
                .col(moment(DocumentRow::ChangedAt))
                .col(ColumnDef::new(DocumentRow::DeletedAt).big_integer())
                .col(ColumnDef::new(DocumentRow::DeletedWith).blob())
                .col(
                    ColumnDef::new(DocumentRow::Version)
                        .big_integer()
                        .not_null(),
                )
                .to_owned(),
        ),
        address_index(
            "document_by_address",
            DocumentRow::Table,
            DocumentRow::Project,
            DocumentRow::Address,
        ),
        index(
            "document_by_folder",
            DocumentRow::Table,
            &[DocumentRow::Project, DocumentRow::Folder],
        ),
        index(
            "document_by_maker",
            DocumentRow::Table,
            &[DocumentRow::MadeBy],
        ),
        index(
            "document_by_changer",
            DocumentRow::Table,
            &[DocumentRow::ChangedBy],
        ),
    ]
}

fn versions() -> Vec<Step> {
    vec![
        Step::Table(
            Table::create()
                .table(DocumentVersionRow::Table)
                .col(id_column(DocumentVersionRow::Id).primary_key())
                .col(id_column(DocumentVersionRow::Document))
                .col(
                    ColumnDef::new(DocumentVersionRow::RecordVersion)
                        .big_integer()
                        .not_null(),
                )
                .col(id_column(DocumentVersionRow::Author))
                .col(
                    ColumnDef::new(DocumentVersionRow::SavedAt)
                        .big_integer()
                        .not_null(),
                )
                .col(ColumnDef::new(DocumentVersionRow::Note).text())
                .col(ColumnDef::new(DocumentVersionRow::Text).text())
                .col(ColumnDef::new(DocumentVersionRow::File).blob())
                .col(ColumnDef::new(DocumentVersionRow::FileName).text())
                .col(
                    ColumnDef::new(DocumentVersionRow::Preview)
                        .text()
                        .not_null(),
                )
                .foreign_key(
                    ForeignKey::create()
                        .from(DocumentVersionRow::Table, DocumentVersionRow::Document)
                        .to(DocumentRow::Table, DocumentRow::Id),
                )
                .foreign_key(
                    ForeignKey::create()
                        .from(DocumentVersionRow::Table, DocumentVersionRow::File)
                        .to(StoredFileRow::Table, StoredFileRow::Hash),
                )
                .to_owned(),
        ),
        // The versions of a document in their order, the newest first.
        Step::Index(
            Index::create()
                .name("document_version_by_document")
                .table(DocumentVersionRow::Table)
                .col(DocumentVersionRow::Document)
                .col(DocumentVersionRow::RecordVersion)
                .unique()
                .to_owned(),
        ),
        index(
            "document_version_by_author",
            DocumentVersionRow::Table,
            &[DocumentVersionRow::Author],
        ),
        // The clean-up asks whether any version points to a file.
        index(
            "document_version_by_file",
            DocumentVersionRow::Table,
            &[DocumentVersionRow::File],
        ),
    ]
}

/// The upload as SQLite makes it again: its issue may be empty, with the three new columns.
const SQLITE_UPLOAD: [&str; 6] = [
    r#"CREATE TABLE "upload_new" ( "id" blob NOT NULL PRIMARY KEY, "issue" blob, "comment" blob, "person" blob NOT NULL, "name" text NOT NULL, "size" integer NOT NULL, "created_at" integer NOT NULL, "updated_at" integer NOT NULL, "project" blob, "folder" blob, "document" blob, FOREIGN KEY ("issue") REFERENCES "issue" ("id") )"#,
    r#"INSERT INTO "upload_new" ("id", "issue", "comment", "person", "name", "size", "created_at", "updated_at", "project", "folder", "document") SELECT "id", "issue", "comment", "person", "name", "size", "created_at", "updated_at", "project", "folder", "document" FROM "upload""#,
    r#"DROP TABLE "upload""#,
    r#"ALTER TABLE "upload_new" RENAME TO "upload""#,
    r#"CREATE INDEX "upload_by_person" ON "upload" ("person")"#,
    r#"CREATE INDEX "upload_by_update" ON "upload" ("updated_at")"#,
];

/// The issue of an upload may be empty.
const POSTGRES_UPLOAD: &str = r#"ALTER TABLE "upload" ALTER COLUMN "issue" DROP NOT NULL"#;

/// The upload gets what it is for among the documents, and its issue may be empty.
fn uploads() -> Vec<Step> {
    let mut steps: Vec<Step> = [UploadRow::Project, UploadRow::Folder, UploadRow::Document]
        .into_iter()
        .map(|column| {
            Step::Alter(
                Table::alter()
                    .table(UploadRow::Table)
                    .add_column(ColumnDef::new(column).blob())
                    .to_owned(),
            )
        })
        .collect();
    steps.push(Step::Sql(FixedSql {
        sqlite: SQLITE_UPLOAD.to_vec(),
        postgres: vec![POSTGRES_UPLOAD],
    }));
    steps
}

/// A row that each permission of documents is due, when the starting roles were made already: the
/// next start gives it (`access/starting.rs`).
fn due_permissions() -> Result<Vec<Step>, sea_query::error::Error> {
    DUE_PERMISSIONS
        .into_iter()
        .map(|key| {
            let mut made = Query::select();
            made.expr(Expr::val(key))
                .from(StartingRolesMadeRow::Table)
                .limit(1);
            let mut due = Query::insert();
            due.into_table(StartingPermissionDueRow::Table)
                .columns([StartingPermissionDueRow::Permission])
                .select_from(made)?;
            Ok(Step::Seed(due))
        })
        .collect()
}

pub(super) fn steps() -> Result<Vec<Step>, sea_query::error::Error> {
    let mut steps = folders();
    steps.extend(documents());
    steps.extend(versions());
    steps.extend(uploads());
    steps.extend(due_permissions()?);
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use bb_core::id::RoleId;
    use bb_testing::{TestResult, each_database};
    use jiff::Timestamp;
    use sea_query::{Expr, IntoIden as _, Query};

    use super::super::old_rows::{insert, old_role};
    use super::super::{Database, latest_version};
    use super::DUE_PERMISSIONS;
    use crate::schema::{StartingPermissionDueRow, StartingRolesMadeRow};
    use crate::test_support::at;

    /// The number of this migration.
    const VERSION: i64 = 76;

    async fn due(database: &Database) -> Result<Vec<String>, bb_testing::Failure> {
        let mut due = Query::select();
        due.column(StartingPermissionDueRow::Permission)
            .from(StartingPermissionDueRow::Table);
        let mut keys = database
            .fetch_all(&due)
            .await?
            .iter()
            .map(|row| row.get::<String>(StartingPermissionDueRow::Permission))
            .collect::<Result<Vec<_>, _>>()?;
        keys.sort();
        Ok(keys)
    }

    #[tokio::test]
    async fn doc_03_migration_76_marks_the_permissions_of_documents_due_where_the_roles_were_made()
    -> TestResult {
        each_database("migration_76_documents", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(VERSION - 1, at(0)).await?;
            old_role(
                &database,
                RoleId::from_parts(Timestamp::UNIX_EPOCH, [1; 10])?,
                0,
            )
            .await?;
            insert(
                &database,
                StartingRolesMadeRow::Table,
                [StartingRolesMadeRow::MadeAt.into_iden()],
                [Expr::val(0_i64)],
            )
            .await?;
            let applied = database.migrate_until(VERSION, at(1)).await?;
            assert_eq!(applied.last(), Some(&VERSION));
            assert!(latest_version() >= VERSION);
            let mut expected: Vec<String> = DUE_PERMISSIONS
                .iter()
                .map(|key| (*key).to_owned())
                .collect();
            expected.sort();
            assert_eq!(due(&database).await?, expected);
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn doc_03_migration_76_marks_nothing_due_on_a_new_server() -> TestResult {
        each_database("migration_76_new_server", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(VERSION, at(0)).await?;
            assert_eq!(due(&database).await?, Vec::<String>::new());
            Ok(())
        })
        .await
    }
}
