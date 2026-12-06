//! Migration 79: restricted folders and documents (DOC-03, ADR-0051, decision 6).
//!
//! Two tables. One row for each restricted folder or document, with its project and whether a
//! folder is also kept from AI; and one row for each of its groups. A row is on a folder or on a
//! document, and goes with it when it is deleted for good. A group that restricts something cannot
//! be deleted (its reference has no action): the use case refuses it first, with the reason. No
//! row names a person; who set a restriction is in its event and the security log. Nothing is
//! copied: no folder or document was restricted before.

use sea_query::{ColumnDef, ForeignKey, ForeignKeyAction, ForeignKeyCreateStatement, Index, Table};

use super::{Step, id_column};
use crate::schema::{DocumentRow, FolderRow, GroupRow, RestrictionGroupRow, RestrictionRow};

/// The reference of `column` of `table` to the folder it is on, which takes the row with it.
fn to_folder<T>(table: T, column: T) -> ForeignKeyCreateStatement
where
    T: sea_query::Iden + Copy + 'static,
{
    ForeignKey::create()
        .from(table, column)
        .to(FolderRow::Table, FolderRow::Id)
        .on_delete(ForeignKeyAction::Cascade)
        .to_owned()
}

/// The reference of `column` of `table` to the document it is on, which takes the row with it.
fn to_document<T>(table: T, column: T) -> ForeignKeyCreateStatement
where
    T: sea_query::Iden + Copy + 'static,
{
    ForeignKey::create()
        .from(table, column)
        .to(DocumentRow::Table, DocumentRow::Id)
        .on_delete(ForeignKeyAction::Cascade)
        .to_owned()
}

/// An index of `table` on `columns`, named `name`, unique when asked.
fn index<T>(name: &str, table: T, columns: &[T], unique: bool) -> Step
where
    T: sea_query::Iden + Copy + 'static,
{
    let mut index = Index::create();
    index.name(name).table(table);
    for column in columns {
        index.col(*column);
    }
    if unique {
        index.unique();
    }
    Step::Index(index)
}

pub(super) fn steps() -> Vec<Step> {
    vec![
        Step::Table(
            Table::create()
                .table(RestrictionRow::Table)
                .col(id_column(RestrictionRow::Project))
                .col(ColumnDef::new(RestrictionRow::Folder).blob())
                .col(ColumnDef::new(RestrictionRow::Document).blob())
                .col(
                    ColumnDef::new(RestrictionRow::KeptFromAi)
                        .boolean()
                        .not_null(),
                )
                .foreign_key(&mut to_folder(
                    RestrictionRow::Table,
                    RestrictionRow::Folder,
                ))
                .foreign_key(&mut to_document(
                    RestrictionRow::Table,
                    RestrictionRow::Document,
                ))
                .to_owned(),
        ),
        // A folder or a document has one restriction; the rule of sight reads those of a project.
        index(
            "document_restriction_by_folder",
            RestrictionRow::Table,
            &[RestrictionRow::Folder],
            true,
        ),
        index(
            "document_restriction_by_document",
            RestrictionRow::Table,
            &[RestrictionRow::Document],
            true,
        ),
        index(
            "document_restriction_by_project",
            RestrictionRow::Table,
            &[RestrictionRow::Project],
            false,
        ),
        Step::Table(
            Table::create()
                .table(RestrictionGroupRow::Table)
                .col(ColumnDef::new(RestrictionGroupRow::Folder).blob())
                .col(ColumnDef::new(RestrictionGroupRow::Document).blob())
                .col(id_column(RestrictionGroupRow::Group))
                .foreign_key(&mut to_folder(
                    RestrictionGroupRow::Table,
                    RestrictionGroupRow::Folder,
                ))
                .foreign_key(&mut to_document(
                    RestrictionGroupRow::Table,
                    RestrictionGroupRow::Document,
                ))
                .foreign_key(
                    ForeignKey::create()
                        .from(RestrictionGroupRow::Table, RestrictionGroupRow::Group)
                        .to(GroupRow::Table, GroupRow::Id),
                )
                .to_owned(),
        ),
        index(
            "document_restriction_group_by_folder",
            RestrictionGroupRow::Table,
            &[RestrictionGroupRow::Folder],
            false,
        ),
        index(
            "document_restriction_group_by_document",
            RestrictionGroupRow::Table,
            &[RestrictionGroupRow::Document],
            false,
        ),
        // Whether a group restricts anything is asked before the group is deleted.
        index(
            "document_restriction_group_by_group",
            RestrictionGroupRow::Table,
            &[RestrictionGroupRow::Group],
            false,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use bb_testing::{TestResult, each_database};

    use super::super::Database;
    use crate::test_support::at;

    #[tokio::test]
    async fn doc_03_migration_79_makes_the_tables_of_restrictions() -> TestResult {
        each_database("migration_79_restricted_documents", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(77, at(0)).await?;
            let ran = database.migrate(at(1)).await?;
            assert!(ran.contains(&79));
            Ok(())
        })
        .await
    }
}
