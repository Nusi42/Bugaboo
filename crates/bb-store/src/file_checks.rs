//! The adapter of the port of the virus check (`bb_app::files::FileCheckStore`, ATT-05, ADR-0052):
//! one row for the check of each stored content, by its hash, which goes with its file (a foreign
//! key that deletes it with the row of the file). A content without a row was stored before the
//! check was ever on.

use bb_app::files::FileCheckStore;
use bb_core::document::DocumentVersion;
use bb_core::file_check::{CheckProblem, CheckState, FileCheck, ScannerText, WaitingFiles};
use bb_core::files::Attachment;
use bb_core::security_log::Digest;
use sea_query::{Expr, ExprTrait as _, InsertStatement, OnConflict, Order, Query, SelectStatement};

use crate::auth::AuthStorage;
use crate::db::{Database, Row, Transaction, to_micros};
use crate::documents::{read_version, version_select};
use crate::error::StoreError;
use crate::files::{attachment_select, read_attachment};
use crate::locks::LockClass;
use crate::schema::{
    AttachmentRow, Computed, DocumentVersionRow, FileCheckRow, FileTextRow, StoredFileRow,
};
use crate::settings::{count_policy_version_up, policy_version};
use crate::text_index::reindex_contents;
use bb_core::settings::FILES_VIRUS_CHECK;
use bb_core::version::Version;

fn bytes_of(hash: Digest) -> Vec<u8> {
    hash.as_bytes().to_vec()
}

fn check_select() -> SelectStatement {
    let mut select = Query::select();
    select
        .columns([
            FileCheckRow::Hash,
            FileCheckRow::State,
            FileCheckRow::CheckedAt,
            FileCheckRow::Scanner,
            FileCheckRow::Finding,
            FileCheckRow::Problem,
            FileCheckRow::FailingSince,
        ])
        .from(FileCheckRow::Table);
    select
}

fn scanner_text(row: &Row, column: FileCheckRow) -> Result<Option<ScannerText>, StoreError> {
    row.get::<Option<String>>(column)?
        .map(|text| ScannerText::new(&text).ok_or(StoreError::Corrupt("a text of the scanner")))
        .transpose()
}

fn read_check(row: &Row) -> Result<FileCheck, StoreError> {
    Ok(FileCheck {
        hash: Digest::from_slice(&row.get::<Vec<u8>>(FileCheckRow::Hash)?)
            .ok_or(StoreError::Corrupt("a file hash"))?,
        state: CheckState::from_code(&row.get::<String>(FileCheckRow::State)?)
            .ok_or(StoreError::Corrupt("a check state"))?,
        checked_at: row.optional_time(FileCheckRow::CheckedAt)?,
        scanner: scanner_text(row, FileCheckRow::Scanner)?,
        finding: scanner_text(row, FileCheckRow::Finding)?,
        problem: row
            .get::<Option<String>>(FileCheckRow::Problem)?
            .map(|code| CheckProblem::from_code(&code).ok_or(StoreError::Corrupt("a problem")))
            .transpose()?,
        failing_since: row.optional_time(FileCheckRow::FailingSince)?,
    })
}

/// The insert of a check; `replace` writes over a check that is there.
fn insert_check(check: &FileCheck, replace: bool) -> Result<InsertStatement, StoreError> {
    let columns = [
        FileCheckRow::Hash,
        FileCheckRow::State,
        FileCheckRow::CheckedAt,
        FileCheckRow::Scanner,
        FileCheckRow::Finding,
        FileCheckRow::Problem,
        FileCheckRow::FailingSince,
    ];
    let mut conflict = OnConflict::column(FileCheckRow::Hash);
    if replace {
        conflict.update_columns(columns.into_iter().skip(1));
    } else {
        conflict.do_nothing();
    }
    let mut insert = Query::insert();
    insert
        .into_table(FileCheckRow::Table)
        .columns(columns)
        .values([
            Expr::val(bytes_of(check.hash)),
            Expr::val(check.state.code()),
            Expr::val(check.checked_at.map(to_micros)),
            Expr::val(check.scanner.as_ref().map(|text| text.as_str().to_owned())),
            Expr::val(check.finding.as_ref().map(|text| text.as_str().to_owned())),
            Expr::val(check.problem.map(CheckProblem::code)),
            Expr::val(check.failing_since.map(to_micros)),
        ])
        .map_err(|_| StoreError::Corrupt("a check of a file"))?
        .on_conflict(conflict);
    Ok(insert)
}

fn count_of(row: Option<&Row>) -> Result<u64, StoreError> {
    match row {
        Some(row) => u64::try_from(row.get::<i64>(Computed::Total)?)
            .map_err(|_| StoreError::Corrupt("a count")),
        None => Ok(0),
    }
}

impl Database {
    /// How many stored contents wait for their virus check, and why the tries fail, if they do:
    /// what the status page shows (ATT-05).
    ///
    /// # Errors
    /// Fails when the database fails or a row is unreadable.
    pub async fn waiting_files(&self) -> Result<WaitingFiles, StoreError> {
        let waiting = || Expr::col(FileCheckRow::State).eq(CheckState::Waiting.code());
        let mut count = Query::select();
        count
            .expr_as(Expr::col(FileCheckRow::Hash).count(), Computed::Total)
            .from(FileCheckRow::Table)
            .and_where(waiting());
        let count = count_of(self.fetch_optional(&count).await?.as_ref())?;
        if count == 0 {
            return Ok(WaitingFiles::default());
        }
        let failing = |order: Order| {
            let mut select = check_select();
            select
                .and_where(waiting())
                .and_where(Expr::col(FileCheckRow::FailingSince).is_not_null())
                .order_by(FileCheckRow::FailingSince, order)
                .limit(1);
            select
        };
        let oldest = self.fetch_optional(&failing(Order::Asc)).await?;
        let newest = self.fetch_optional(&failing(Order::Desc)).await?;
        Ok(WaitingFiles {
            count,
            problem: newest
                .as_ref()
                .map(read_check)
                .transpose()?
                .and_then(|check| check.problem),
            failing_since: oldest
                .as_ref()
                .map(read_check)
                .transpose()?
                .and_then(|check| check.failing_since),
        })
    }
}

impl FileCheckStore for AuthStorage {
    async fn virus_check_version(&self) -> Result<i64, StoreError> {
        policy_version(self.database(), FILES_VIRUS_CHECK.definition().key()).await
    }

    async fn count_virus_check_up(
        transaction: &mut Transaction,
        version: Version,
    ) -> Result<bool, StoreError> {
        count_policy_version_up(
            transaction,
            FILES_VIRUS_CHECK.definition().key(),
            version.get(),
        )
        .await
    }

    async fn file_check_in(
        transaction: &mut Transaction,
        hash: Digest,
    ) -> Result<Option<FileCheck>, StoreError> {
        let mut select = check_select();
        select.and_where(Expr::col(FileCheckRow::Hash).eq(bytes_of(hash)));
        transaction
            .fetch_optional(&select)
            .await?
            .as_ref()
            .map(read_check)
            .transpose()
    }

    async fn file_checks(&self, hashes: &[Digest]) -> Result<Vec<FileCheck>, StoreError> {
        if hashes.is_empty() {
            return Ok(Vec::new());
        }
        let mut select = check_select();
        select.and_where(
            Expr::col(FileCheckRow::Hash)
                .is_in(hashes.iter().copied().map(bytes_of).collect::<Vec<_>>()),
        );
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_check)
            .collect()
    }

    async fn put_file_check(&self, check: &FileCheck) -> Result<(), StoreError> {
        self.database().execute(&insert_check(check, true)?).await?;
        Ok(())
    }

    async fn waiting_files(&self) -> Result<WaitingFiles, StoreError> {
        self.database().waiting_files().await
    }

    async fn files_to_check(&self, limit: u64) -> Result<Vec<Digest>, StoreError> {
        let mut select = Query::select();
        select
            .column((StoredFileRow::Table, StoredFileRow::Hash))
            .from(StoredFileRow::Table)
            .left_join(
                FileCheckRow::Table,
                Expr::col((FileCheckRow::Table, FileCheckRow::Hash))
                    .equals((StoredFileRow::Table, StoredFileRow::Hash)),
            )
            .and_where(
                Expr::col((FileCheckRow::Table, FileCheckRow::Hash))
                    .is_null()
                    .or(Expr::col((FileCheckRow::Table, FileCheckRow::State))
                        .eq(CheckState::Unchecked.code())
                        .and(Expr::col((FileCheckRow::Table, FileCheckRow::Problem)).is_null()))
                    .or(Expr::col((FileCheckRow::Table, FileCheckRow::State))
                        .eq(CheckState::Waiting.code())),
            )
            .order_by((StoredFileRow::Table, StoredFileRow::CreatedAt), Order::Asc)
            .order_by((StoredFileRow::Table, StoredFileRow::Hash), Order::Asc)
            .limit(limit);
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(|row| {
                Digest::from_slice(&row.get::<Vec<u8>>(StoredFileRow::Hash)?)
                    .ok_or(StoreError::Corrupt("a file hash"))
            })
            .collect()
    }

    async fn attachments_of_file(&self, hash: Digest) -> Result<Vec<Attachment>, StoreError> {
        let mut select = attachment_select();
        select
            .and_where(Expr::col(AttachmentRow::File).eq(bytes_of(hash)))
            .order_by(AttachmentRow::Id, Order::Asc);
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_attachment)
            .collect()
    }

    async fn versions_of_file(&self, hash: Digest) -> Result<Vec<DocumentVersion>, StoreError> {
        let mut select = version_select();
        select
            .and_where(Expr::col(DocumentVersionRow::File).eq(bytes_of(hash)))
            .order_by(DocumentVersionRow::Id, Order::Asc);
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_version)
            .collect()
    }

    async fn start_file_check(
        transaction: &mut Transaction,
        check: &FileCheck,
    ) -> Result<bool, StoreError> {
        Ok(transaction.execute(&insert_check(check, false)?).await? > 0)
    }

    async fn hold_back_file(
        transaction: &mut Transaction,
        check: &FileCheck,
    ) -> Result<(), StoreError> {
        // The lock the keeping of a text read from a file takes too: a text read while the content
        // was given and kept after this change is never kept (`document_search::store_file_text`).
        transaction.advisory_lock(LockClass::TextIndex, 0).await?;
        transaction.execute(&insert_check(check, true)?).await?;
        // Held-back content is given to nobody, its text for search included (ADR-0052, decision
        // 3): a text read while it was given goes, and the index forgets it in the same change.
        let mut forget = Query::delete();
        forget
            .from_table(FileTextRow::Table)
            .and_where(Expr::col(FileTextRow::Hash).eq(bytes_of(check.hash)));
        transaction.execute(&forget).await?;
        reindex_contents(transaction, &[check.hash]).await
    }

    async fn let_waiting_files_through(
        transaction: &mut Transaction,
    ) -> Result<Vec<Digest>, StoreError> {
        let mut waiting = Query::select();
        waiting
            .column(FileCheckRow::Hash)
            .from(FileCheckRow::Table)
            .and_where(Expr::col(FileCheckRow::State).eq(CheckState::Waiting.code()));
        let through = transaction
            .fetch_all(&waiting)
            .await?
            .iter()
            .map(|row| {
                Digest::from_slice(&row.get::<Vec<u8>>(FileCheckRow::Hash)?)
                    .ok_or(StoreError::Corrupt("a file hash"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut update = Query::update();
        update
            .table(FileCheckRow::Table)
            .values([
                (FileCheckRow::State, Expr::val(CheckState::Unchecked.code())),
                (FileCheckRow::Problem, Expr::val(None::<String>)),
                (FileCheckRow::FailingSince, Expr::val(None::<i64>)),
            ])
            .and_where(Expr::col(FileCheckRow::State).eq(CheckState::Waiting.code()));
        transaction.execute(&update).await?;
        Ok(through)
    }
}
