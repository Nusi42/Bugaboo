//! Migration 79: restricted folders and documents (DOC-03, ADR-0051, decision 6).
//!
//! Two tables. One row for each restricted folder or document, with its project and whether a
//! folder is also kept from AI; and one row for each of its groups, each group once. A row is on a
//! folder or on a document, never both (a check of the table): a restriction goes with its folder
//! or document when that is deleted for good, and its groups go with it. A group that restricts something cannot
//! be deleted (its reference has no action): the use case refuses it first, with the reason. No
//! row names a person; who set a restriction is in its event and the security log. Nothing is
//! copied: no folder or document was restricted before.

use sea_query::{
    ColumnDef, Cond, Expr, ExprTrait as _, ForeignKey, ForeignKeyAction, ForeignKeyCreateStatement,
    Index, Table,
};

use super::{Step, id_column};
use crate::schema::{DocumentRow, FolderRow, GroupRow, RestrictionGroupRow, RestrictionRow};

/// The reference of `column` of `table` to `to` (a table and its column), which takes the row with
/// what it points to.
fn going_with<T, U>(table: T, column: T, to: (U, U)) -> ForeignKeyCreateStatement
where
    T: sea_query::Iden + Copy + 'static,
    U: sea_query::Iden + Copy + 'static,
{
    ForeignKey::create()
        .from(table, column)
        .to(to.0, to.1)
        .on_delete(ForeignKeyAction::Cascade)
        .to_owned()
}

/// The condition that a row is on a folder or on a document, never both and never neither.
fn on_one<T>(folder: T, document: T) -> Cond
where
    T: sea_query::Iden + Copy + 'static,
{
    Cond::any()
        .add(
            Expr::col(folder)
                .is_not_null()
                .and(Expr::col(document).is_null()),
        )
        .add(
            Expr::col(folder)
                .is_null()
                .and(Expr::col(document).is_not_null()),
        )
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

fn restrictions() -> Vec<Step> {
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
                .check(on_one(RestrictionRow::Folder, RestrictionRow::Document))
                .foreign_key(&mut going_with(
                    RestrictionRow::Table,
                    RestrictionRow::Folder,
                    (FolderRow::Table, FolderRow::Id),
                ))
                .foreign_key(&mut going_with(
                    RestrictionRow::Table,
                    RestrictionRow::Document,
                    (DocumentRow::Table, DocumentRow::Id),
                ))
                .to_owned(),
        ),
        // A folder or a document has one restriction, which its groups point to; the rule of
        // sight reads those of a project.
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
    ]
}

fn groups() -> Vec<Step> {
    vec![
        Step::Table(
            Table::create()
                .table(RestrictionGroupRow::Table)
                .col(ColumnDef::new(RestrictionGroupRow::Folder).blob())
                .col(ColumnDef::new(RestrictionGroupRow::Document).blob())
                .col(id_column(RestrictionGroupRow::Group))
                .check(on_one(
                    RestrictionGroupRow::Folder,
                    RestrictionGroupRow::Document,
                ))
                // A group row belongs to its restriction and goes with it.
                .foreign_key(&mut going_with(
                    RestrictionGroupRow::Table,
                    RestrictionGroupRow::Folder,
                    (RestrictionRow::Table, RestrictionRow::Folder),
                ))
                .foreign_key(&mut going_with(
                    RestrictionGroupRow::Table,
                    RestrictionGroupRow::Document,
                    (RestrictionRow::Table, RestrictionRow::Document),
                ))
                .foreign_key(
                    ForeignKey::create()
                        .from(RestrictionGroupRow::Table, RestrictionGroupRow::Group)
                        .to(GroupRow::Table, GroupRow::Id),
                )
                .to_owned(),
        ),
        // A group is named once in a restriction.
        index(
            "document_restriction_group_by_folder",
            RestrictionGroupRow::Table,
            &[RestrictionGroupRow::Folder, RestrictionGroupRow::Group],
            true,
        ),
        index(
            "document_restriction_group_by_document",
            RestrictionGroupRow::Table,
            &[RestrictionGroupRow::Document, RestrictionGroupRow::Group],
            true,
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

pub(super) fn steps() -> Vec<Step> {
    let mut steps = restrictions();
    steps.extend(groups());
    steps
}

#[cfg(test)]
mod tests {
    use bb_testing::{TestResult, each_database};
    use sea_query::{Expr, IntoIden as _};

    use super::super::Database;
    use super::super::old_rows::insert;
    use crate::schema::RestrictionRow;
    use crate::test_support::at;

    #[tokio::test]
    async fn doc_03_migration_79_makes_the_tables_of_restrictions() -> TestResult {
        each_database("migration_79_restricted_documents", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(77, at(0)).await?;
            let ran = database.migrate(at(1)).await?;
            assert!(ran.contains(&79));
            // A restriction is on a folder or on a document: a row on neither is refused.
            let on_nothing = insert(
                &database,
                RestrictionRow::Table,
                [
                    RestrictionRow::Project.into_iden(),
                    RestrictionRow::KeptFromAi.into_iden(),
                ],
                [Expr::val(vec![1_u8; 16]), Expr::val(false)],
            )
            .await;
            assert!(on_nothing.is_err());
            Ok(())
        })
        .await
    }
}
