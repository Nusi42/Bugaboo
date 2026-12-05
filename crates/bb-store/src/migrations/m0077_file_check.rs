//! Migration 77: the virus check of stored files (ATT-05, ADR-0052): for each stored content its
//! state (waiting, clean, held back, or unchecked when it was let through), when the scanner
//! answered and in which version, the name it gave what it found, and why the last try gave no
//! answer that counts. A content without a row was stored before the check was ever on and stays
//! *Unchecked*, so the files already there need no row: nothing is copied.

use sea_query::{ColumnDef, ForeignKey, ForeignKeyAction, Index, Table};

use super::Step;
use crate::schema::{FileCheckRow, StoredFileRow};

pub(super) fn steps() -> Vec<Step> {
    vec![
        Step::Table(
            Table::create()
                .table(FileCheckRow::Table)
                .col(
                    ColumnDef::new(FileCheckRow::Hash)
                        .blob()
                        .not_null()
                        .primary_key(),
                )
                .col(ColumnDef::new(FileCheckRow::State).text().not_null())
                .col(ColumnDef::new(FileCheckRow::CheckedAt).big_integer())
                .col(ColumnDef::new(FileCheckRow::Scanner).text())
                .col(ColumnDef::new(FileCheckRow::Finding).text())
                .col(ColumnDef::new(FileCheckRow::Problem).text())
                .col(ColumnDef::new(FileCheckRow::FailingSince).big_integer())
                // The check goes with its file, whichever job deletes the file.
                .foreign_key(
                    ForeignKey::create()
                        .from(FileCheckRow::Table, FileCheckRow::Hash)
                        .to(StoredFileRow::Table, StoredFileRow::Hash)
                        .on_delete(ForeignKeyAction::Cascade),
                )
                .to_owned(),
        ),
        // The status page counts the files that wait, and the check of the files stored before
        // finds the unchecked ones, without reading the others.
        Step::Index(
            Index::create()
                .name("file_check_by_state")
                .table(FileCheckRow::Table)
                .col(FileCheckRow::State)
                .col(FileCheckRow::FailingSince)
                .to_owned(),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use bb_app::files::FileCheckStore as _;
    use bb_core::file_check::{CheckState, FileCheck};
    use bb_core::security_log::Digest;
    use bb_testing::{TestResult, each_database};
    use sea_query::{Expr, IntoIden as _};

    use super::super::Database;
    use super::super::old_rows::insert;
    use crate::anchor::LogSeal;
    use crate::auth::AuthStorage;
    use crate::schema::StoredFileRow;
    use crate::test_support::at;

    #[tokio::test]
    async fn att_05_migration_77_leaves_the_files_stored_before_unchecked() -> TestResult {
        each_database("migration_77_file_check", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(75, at(0)).await?;
            let hash = Digest::from_slice(&[3; 32]).ok_or("a hash")?;
            insert(
                &database,
                StoredFileRow::Table,
                [
                    StoredFileRow::Hash.into_iden(),
                    StoredFileRow::Size.into_iden(),
                    StoredFileRow::MediaType.into_iden(),
                    StoredFileRow::Preview.into_iden(),
                    StoredFileRow::CreatedAt.into_iden(),
                ],
                [
                    Expr::val(hash.as_bytes().to_vec()),
                    Expr::val(4_i64),
                    Expr::val("text/plain"),
                    Expr::val("without"),
                    Expr::val(0_i64),
                ],
            )
            .await?;
            let ran = database.migrate(at(1)).await?;
            assert!(ran.contains(&77));
            let folder = tempfile::tempdir()?;
            let keys = std::sync::Arc::new(database.open_keys(&folder.path().join("keys")).await?);
            let seal = LogSeal::new(&keys, folder.path().join("head.log"));
            let storage = AuthStorage::new(database, keys, seal);
            assert_eq!(storage.file_check(hash).await?, None);
            assert_eq!(storage.files_to_check(10).await?, vec![hash]);
            assert_eq!(CheckState::of(None), CheckState::Unchecked);
            // A check written now goes with its file.
            storage.put_file_check(&FileCheck::waiting(hash)).await?;
            assert_eq!(
                storage.file_check(hash).await?.map(|check| check.state),
                Some(CheckState::Waiting)
            );
            Ok(())
        })
        .await
    }
}
