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
    use sea_query::{DynIden, Expr, ExprTrait as _, IntoIden as _, Query};

    use super::super::Database;
    use super::super::old_rows::insert;
    use crate::schema::{FolderRow, GroupRow, RestrictionGroupRow, RestrictionRow};
    use crate::test_support::at;

    /// The bytes of an ID, made from one number.
    fn id(number: u8) -> Vec<u8> {
        vec![number; 16]
    }

    /// A folder of a project, a group, and a restriction of the folder to the group, as rows.
    async fn restricted_folder(database: &Database) -> TestResult {
        let folder: [DynIden; 12] = [
            FolderRow::Id.into_iden(),
            FolderRow::Address.into_iden(),
            FolderRow::Project.into_iden(),
            FolderRow::Parent.into_iden(),
            FolderRow::Name.into_iden(),
            FolderRow::MadeBy.into_iden(),
            FolderRow::MadeAt.into_iden(),
            FolderRow::ChangedBy.into_iden(),
            FolderRow::ChangedAt.into_iden(),
            FolderRow::DeletedAt.into_iden(),
            FolderRow::DeletedWith.into_iden(),
            FolderRow::Version.into_iden(),
        ];
        insert(
            database,
            FolderRow::Table,
            folder,
            [
                Expr::val(id(1)),
                Expr::val("ABCDEFGH"),
                Expr::val(id(2)),
                Expr::val(Option::<Vec<u8>>::None),
                Expr::val("Contracts"),
                Expr::val(id(3)),
                Expr::val(0_i64),
                Expr::val(id(3)),
                Expr::val(0_i64),
                Expr::val(Option::<i64>::None),
                Expr::val(Option::<Vec<u8>>::None),
                Expr::val(1_i64),
            ],
        )
        .await?;
        insert(
            database,
            GroupRow::Table,
            [
                GroupRow::Id.into_iden(),
                GroupRow::Name.into_iden(),
                GroupRow::Version.into_iden(),
            ],
            [Expr::val(id(4)), Expr::val("Legal"), Expr::val(1_i64)],
        )
        .await?;
        insert(
            database,
            RestrictionRow::Table,
            [
                RestrictionRow::Project.into_iden(),
                RestrictionRow::Folder.into_iden(),
                RestrictionRow::KeptFromAi.into_iden(),
            ],
            [Expr::val(id(2)), Expr::val(id(1)), Expr::val(false)],
        )
        .await
    }

    /// Names the group in the restriction of the folder.
    async fn group_row(database: &Database) -> TestResult {
        insert(
            database,
            RestrictionGroupRow::Table,
            [
                RestrictionGroupRow::Folder.into_iden(),
                RestrictionGroupRow::Group.into_iden(),
            ],
            [Expr::val(id(1)), Expr::val(id(4))],
        )
        .await
    }

    #[tokio::test]
    async fn doc_03_migration_79_keeps_the_rows_of_a_restriction_whole() -> TestResult {
        each_database("migration_79_restricted_documents", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(77, at(0)).await?;
            let ran = database.migrate(at(1)).await?;
            assert!(ran.contains(&79));
            // A restriction is on a folder or on a document: a row on neither is refused by the
            // check of the table.
            let on_nothing = insert(
                &database,
                RestrictionRow::Table,
                [
                    RestrictionRow::Project.into_iden(),
                    RestrictionRow::KeptFromAi.into_iden(),
                ],
                [Expr::val(id(2)), Expr::val(false)],
            )
            .await
            .err()
            .ok_or("a restriction on nothing was taken")?;
            assert!(
                on_nothing.to_string().to_lowercase().contains("check"),
                "{on_nothing}"
            );
            // A group is named once in a restriction.
            restricted_folder(&database).await?;
            group_row(&database).await?;
            assert!(group_row(&database).await.is_err());
            // The groups go with their restriction.
            let mut gone = Query::delete();
            gone.from_table(RestrictionRow::Table)
                .and_where(Expr::col(RestrictionRow::Folder).eq(id(1)));
            database.execute(&gone).await?;
            let mut left = Query::select();
            left.column(RestrictionGroupRow::Group)
                .from(RestrictionGroupRow::Table);
            assert!(database.fetch_all(&left).await?.is_empty());
            Ok(())
        })
        .await
    }
}
