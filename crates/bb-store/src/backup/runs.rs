//! The records of the backups made and restored (migration 54), and of the master keys that were
//! exported (migration 88). The one recorder,
//! `bb_app::backups::record_backup_run`, writes each with its domain event and its line in the
//! security log (ADR-0046, decisions 3 and 4).

use bb_core::backup::form::BackupForm;
use bb_core::backup::key_export::ENCRYPTION_MIGRATION;
use bb_core::backup::name::BackupName;
use bb_core::backup::run::{BackupEvent, BackupMaker, BackupRun};
use bb_core::id::UserId;
use bb_core::security_log::Digest;
use bb_core::settings::BACKUPS_ENCRYPTED;
use bb_core::technical::TechnicalName;
use bb_core::version::Version;
use jiff::Timestamp;
use sea_query::{Expr, ExprTrait as _, OnConflict, Order, Query};

use crate::auth::AuthStorage;
use crate::db::{Database, Row, StoredId as _, Transaction, to_micros};
use crate::error::StoreError;
use crate::locks::LockClass;
use crate::schema::{BackupRunRow as Columns, KeyExportRow};
use crate::settings::{Scopes, count_policy_version_up, policy_version};

const COLUMNS: [Columns; 10] = [
    Columns::Id,
    Columns::Event,
    Columns::Name,
    Columns::Size,
    Columns::Checksum,
    Columns::Maker,
    Columns::Person,
    Columns::At,
    Columns::LostFrom,
    Columns::LostTo,
];

async fn insert(transaction: &mut Transaction, run: &BackupRun) -> Result<(), StoreError> {
    let mut insert = Query::insert();
    insert
        .into_table(Columns::Table)
        .columns(COLUMNS)
        .values([
            Expr::val(run.id.stored()),
            Expr::val(run.event.code()),
            Expr::val(run.name.to_string()),
            Expr::val(run.size),
            Expr::val(run.checksum.as_bytes().to_vec()),
            Expr::val(run.maker.code()),
            Expr::val(run.person.map(UserId::stored)),
            Expr::val(to_micros(run.at)),
            Expr::val(run.lost_from),
            Expr::val(run.lost_to),
        ])
        .map_err(|_| StoreError::Corrupt("a backup record"))?;
    transaction.execute(&insert).await.map(|_| ())
}

fn read(row: &Row) -> Result<BackupRun, StoreError> {
    let word = |column| -> Result<String, StoreError> { row.get(column) };
    let checksum: Vec<u8> = row.get(Columns::Checksum)?;
    Ok(BackupRun {
        id: row.id(Columns::Id)?,
        event: BackupEvent::from_code(&word(Columns::Event)?)
            .ok_or(StoreError::Corrupt("what happened to a backup"))?,
        name: BackupName::parse(&word(Columns::Name)?)
            .ok_or(StoreError::Corrupt("the name of a backup"))?,
        size: row.get(Columns::Size)?,
        checksum: Digest::from_slice(&checksum)
            .ok_or(StoreError::Corrupt("the checksum of a backup"))?,
        maker: BackupMaker::from_code(&word(Columns::Maker)?)
            .ok_or(StoreError::Corrupt("who made a backup"))?,
        person: row.optional_id(Columns::Person)?,
        at: row.time(Columns::At)?,
        lost_from: row.get(Columns::LostFrom)?,
        lost_to: row.get(Columns::LostTo)?,
    })
}

impl Database {
    /// The newest `limit` records of backups made and restored, newest first.
    ///
    /// # Errors
    /// Fails when the database fails or a record cannot be read.
    pub async fn backup_runs(&self, limit: u64) -> Result<Vec<BackupRun>, StoreError> {
        let mut select = Query::select();
        select
            .columns(COLUMNS)
            .from(Columns::Table)
            .order_by(Columns::At, Order::Desc)
            .limit(limit);
        self.fetch_all(&select).await?.iter().map(read).collect()
    }
}

impl Database {
    /// Whether this database has the question of encrypted backups: the table of the exported keys
    /// is there, and the setting counts (migration 88). An older one was never asked, and its
    /// backups are made as they always were (SEC-20).
    ///
    /// # Errors
    /// Fails when the database fails.
    pub async fn asks_about_encryption(&self) -> Result<bool, StoreError> {
        Ok(self
            .applied_migrations()
            .await?
            .iter()
            .any(|record| record.version == ENCRYPTION_MIGRATION))
    }

    /// Forgets every export of the master keys: `bugaboo keys import` put another master key in
    /// place, which was not exported from here although its ID may be the same. A database of
    /// before migration 88 has none.
    ///
    /// # Errors
    /// Fails when the database fails.
    pub async fn forget_key_exports(&self) -> Result<(), StoreError> {
        if !self.asks_about_encryption().await? {
            return Ok(());
        }
        let mut delete = Query::delete();
        delete.from_table(KeyExportRow::Table);
        self.execute(&delete).await.map(|_| ())
    }

    /// Writes down an export of the master key `key` without its event and its line in the security
    /// log: the tests of `bugaboo keys import` need one in a database that holds nothing else.
    ///
    /// # Errors
    /// Fails when the database fails.
    #[cfg(any(test, feature = "testing"))]
    pub async fn put_key_export_alone(
        &self,
        key: &TechnicalName,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        use bb_app::backups::BackupStore as _;
        let mut transaction = self.begin().await?;
        AuthStorage::put_key_export(&mut transaction, key, at).await?;
        transaction.commit().await
    }

    /// The form the stored setting `backups.encrypted` gives a backup, read without the keys (the
    /// settings are not encrypted): `None` for a database whose people were never asked
    /// ([`Self::asks_about_encryption`]).
    ///
    /// # Errors
    /// Fails when the database fails.
    pub async fn stored_backup_form(&self) -> Result<Option<BackupForm>, StoreError> {
        if !self.asks_about_encryption().await? {
            return Ok(None);
        }
        let layers = self
            .setting_layers(&Scopes {
                project: None,
                person: None,
            })
            .await?;
        Ok(Some(BackupForm::of_setting(layers.yes(&BACKUPS_ENCRYPTED))))
    }
}

impl bb_app::backups::BackupStore for AuthStorage {
    async fn backup_runs(&self, limit: u64) -> Result<Vec<BackupRun>, StoreError> {
        self.database().backup_runs(limit).await
    }

    async fn insert_backup_run(
        transaction: &mut Transaction,
        run: &BackupRun,
    ) -> Result<(), StoreError> {
        insert(transaction, run).await
    }

    async fn lock_backup_asks(transaction: &mut Transaction) -> Result<(), StoreError> {
        transaction.advisory_lock(LockClass::BackupAsks, 0).await
    }

    async fn newest_key_exported_at(&self) -> Result<Option<Timestamp>, StoreError> {
        let newest = self.key_ring().newest()?;
        let mut select = Query::select();
        select
            .column(KeyExportRow::ExportedAt)
            .from(KeyExportRow::Table)
            .and_where(Expr::col(KeyExportRow::KeyId).eq(newest.id().as_str()));
        self.database()
            .fetch_optional(&select)
            .await?
            .map(|row| row.time(KeyExportRow::ExportedAt))
            .transpose()
    }

    async fn backup_encryption_version(&self) -> Result<i64, StoreError> {
        policy_version(self.database(), BACKUPS_ENCRYPTED.definition().key()).await
    }

    async fn put_key_export(
        transaction: &mut Transaction,
        key: &TechnicalName,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        let mut insert = Query::insert();
        insert
            .into_table(KeyExportRow::Table)
            .columns([KeyExportRow::KeyId, KeyExportRow::ExportedAt])
            .values([Expr::val(key.as_str()), Expr::val(to_micros(at))])
            .map_err(|_| StoreError::Corrupt("an export of the keys"))?
            .on_conflict(
                OnConflict::column(KeyExportRow::KeyId)
                    .update_column(KeyExportRow::ExportedAt)
                    .to_owned(),
            );
        transaction.execute(&insert).await.map(|_| ())
    }

    async fn forget_key_export(
        transaction: &mut Transaction,
        key: &TechnicalName,
    ) -> Result<(), StoreError> {
        let mut delete = Query::delete();
        delete
            .from_table(KeyExportRow::Table)
            .and_where(Expr::col(KeyExportRow::KeyId).eq(key.as_str()));
        transaction.execute(&delete).await.map(|_| ())
    }

    async fn count_backup_encryption_up(
        transaction: &mut Transaction,
        version: Version,
    ) -> Result<bool, StoreError> {
        count_policy_version_up(
            transaction,
            BACKUPS_ENCRYPTED.definition().key(),
            version.get(),
        )
        .await
    }
}
