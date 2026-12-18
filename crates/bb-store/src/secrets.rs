//! Stored secrets (SEC-16): mail password, AI keys, OIDC client secrets, webhook signing keys.
//!
//! **Envelope encryption.** Every secret gets a key of its own (32 random bytes). The value is
//! encrypted with that key and the key is encrypted ("wrapped") with the newest master key, both
//! with XChaCha20-Poly1305 and a fresh random 24-byte nonce. The ID of the master key is stored
//! with the secret. The name of the secret (and the key ID) are part of what the encryption
//! authenticates, so a row copied to another name or tampered with fails to decrypt.
//!
//! **Rotation** ([`Database::rotate_master_key`]) adds a master key and wraps every secret's key
//! again with it; the values themselves are not touched. Old master keys leave the key file only
//! when nothing uses them: no secret, and no backup that one of them ever wrapped, which only
//! [`Database::drop_master_key`] gives up. Every step leaves a state that still decrypts.

use bb_core::secret::StoredSecret;
use bb_core::technical::TechnicalName;
use jiff::Timestamp;
use sea_query::{Expr, ExprTrait as _, Order, Query, SelectStatement};
use zeroize::Zeroizing;

use crate::db::Transaction;
use crate::db::{Database, Row, to_micros};
use crate::envelope::{
    ContentKey, KeyUse, NONCE_LENGTH, WrappedKey, content_key, context, open, seal, unwrap_key,
    wrap_key,
};
use crate::error::{SecretProblem, StoreError};
use crate::keys::{KeyRing, MasterKey, NoBackupRunning, OpenMode, random_bytes};
use crate::schema::{Secret as Columns, SecurityLog, SecurityLogCheckpoint};

const VALUE_LABEL: &[u8] = b"bugaboo.secret.value.v1";

/// What the encryption of a value authenticates besides it: which secret it is.
fn value_context(name: &TechnicalName) -> Vec<u8> {
    context(&[VALUE_LABEL, name.as_str().as_bytes()])
}

/// The key of a secret, decrypted with the master key that wrapped it.
fn key_of(keys: &KeyRing, secret: &StoredSecret) -> Result<ContentKey, StoreError> {
    let wrapped = WrappedKey {
        key_id: secret.key_id.clone(),
        wrapped: secret.wrapped_key.clone(),
        nonce: secret.wrapped_nonce.clone(),
    };
    unwrap_key(keys, KeyUse::Secret(&secret.name), &wrapped)
}

/// The value of a stored secret, opened with the master key that wrapped its key.
fn value_of(keys: &KeyRing, secret: &StoredSecret) -> Result<Zeroizing<Vec<u8>>, StoreError> {
    let secret_key = key_of(keys, secret)?;
    open(
        &secret_key,
        &secret.nonce,
        &value_context(&secret.name),
        &secret.ciphertext,
    )
}

/// Whether `keys` opens every secret of `secrets`: what a restore checks before it replaces
/// anything (ADR-0046, decision 1), since a backup holds no keys.
pub(crate) fn keys_open(keys: &KeyRing, secrets: &[StoredSecret]) -> bool {
    secrets.iter().all(|secret| key_of(keys, secret).is_ok())
}

impl Database {
    /// Every stored secret, as stored (still encrypted): for the check of a backup's copy before a
    /// restore.
    pub(crate) async fn stored_secrets(&self) -> Result<Vec<StoredSecret>, StoreError> {
        let mut select = Query::select();
        select.columns(all_columns()).from(Columns::Table);
        self.fetch_all(&select)
            .await?
            .iter()
            .map(read_secret)
            .collect()
    }

    /// Opens the key files in `folder` (the `keys/` folder of the data folder). The files are
    /// made only on the very first start, when the database holds nothing that needs them. If the
    /// database has secrets or a security log and a key file is missing, this refuses, because
    /// new keys could never read what the old ones protected (SEC-16).
    ///
    /// # Errors
    /// Fails with [`StoreError::KeysMissing`] as described, and when a file cannot be read or is
    /// damaged.
    pub async fn open_keys(&self, folder: &std::path::Path) -> Result<KeyRing, StoreError> {
        let has_data = self.holds_key_bound_data().await?;
        let mode = if has_data {
            OpenMode::ExistingOnly
        } else {
            OpenMode::CreateMissing
        };
        KeyRing::open(folder, mode)
    }

    /// Whether the database holds anything that only the key files can make sense of: stored
    /// secrets or a security log. `bugaboo keys import` never replaces a key such data needs.
    ///
    /// # Errors
    /// Fails when the database fails.
    pub async fn holds_key_bound_data(&self) -> Result<bool, StoreError> {
        let mut secrets = Query::select();
        secrets.column(Columns::Name).from(Columns::Table).limit(1);
        let mut entries = Query::select();
        entries
            .column(SecurityLog::Seq)
            .from(SecurityLog::Table)
            .limit(1);
        let mut checkpoints = Query::select();
        checkpoints
            .column(SecurityLogCheckpoint::Seq)
            .from(SecurityLogCheckpoint::Table)
            .limit(1);
        for select in [&secrets, &entries, &checkpoints] {
            if self.fetch_optional(select).await?.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Stores a secret, replacing the one with the same name. The master key is taken from the
    /// key file as it is now; if a rotation retired that key while the secret was written, the
    /// write is done again with the new key.
    ///
    /// # Errors
    /// Fails when the system gives no secure random bytes, or when the database fails.
    pub async fn put_secret(
        &self,
        keys: &KeyRing,
        name: &TechnicalName,
        value: &[u8],
        now: Timestamp,
    ) -> Result<(), StoreError> {
        for _ in 0..3 {
            let master = keys.newest()?;
            self.store_secret(&master, name, value, now).await?;
            if keys.get(master.id())?.is_some() {
                return Ok(());
            }
        }
        Err(StoreError::Contended)
    }

    async fn store_secret(
        &self,
        master: &MasterKey,
        name: &TechnicalName,
        value: &[u8],
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let secret = sealed_secret(master, name, value, now)?;
        let mut transaction = self.begin().await?;
        write_secret(&mut transaction, &secret).await?;
        transaction.commit().await
    }

    /// The value of a secret. The bytes are wiped from memory when the result is dropped.
    ///
    /// # Errors
    /// Fails with [`SecretProblem::Missing`] for an unknown name, with
    /// [`SecretProblem::UnknownKey`] when the master key that wrapped it is gone, with
    /// [`SecretProblem::Tampered`] when the stored data was changed, and when the database fails.
    pub async fn get_secret(
        &self,
        keys: &KeyRing,
        name: &TechnicalName,
    ) -> Result<Zeroizing<Vec<u8>>, StoreError> {
        let mut select = Query::select();
        select
            .columns(all_columns())
            .from(Columns::Table)
            .and_where(Expr::col(Columns::Name).eq(name.as_str()));
        let row = self
            .fetch_optional(&select)
            .await?
            .ok_or(StoreError::Secret(SecretProblem::Missing))?;
        value_of(keys, &read_secret(&row)?)
    }

    /// Deletes a secret. Returns `false` when there was none.
    ///
    /// # Errors
    /// Fails when the database fails.
    pub async fn delete_secret(&self, name: &TechnicalName) -> Result<bool, StoreError> {
        let mut delete = Query::delete();
        delete
            .from_table(Columns::Table)
            .and_where(Expr::col(Columns::Name).eq(name.as_str()));
        Ok(self.execute(&delete).await? > 0)
    }

    /// Deletes a secret inside a change, so it goes or stays with the rest of the change.
    ///
    /// # Errors
    /// Fails when the database fails.
    pub async fn delete_secret_in(
        transaction: &mut Transaction,
        name: &TechnicalName,
    ) -> Result<bool, StoreError> {
        let mut delete = Query::delete();
        delete
            .from_table(Columns::Table)
            .and_where(Expr::col(Columns::Name).eq(name.as_str()));
        Ok(transaction.execute(&delete).await? > 0)
    }

    /// The names of all secrets, in order.
    ///
    /// # Errors
    /// Fails when the database fails.
    pub async fn secret_names(&self) -> Result<Vec<TechnicalName>, StoreError> {
        let mut select = Query::select();
        select
            .column(Columns::Name)
            .from(Columns::Table)
            .order_by(Columns::Name, Order::Asc);
        self.fetch_all(&select)
            .await?
            .iter()
            .map(|row| {
                TechnicalName::new(&row.get::<String>(Columns::Name)?)
                    .map_err(|_| StoreError::Corrupt("a secret name"))
            })
            .collect()
    }

    /// Rotates the master key: adds a new one to the key file, wraps the key of every secret
    /// with it (the values are not touched), and then drops the old master keys nothing uses. One
    /// that wrapped a backup stays, for opening only.
    /// Returns how many secrets were re-wrapped. The log key does not change, so the security
    /// log is not touched.
    ///
    /// A secret that is replaced while the rotation runs is not overwritten with an old copy:
    /// each row is changed only if it is still the one that was read (so PostgreSQL, where two
    /// transactions can run side by side, cannot lose the newer value). If the row changed, it is
    /// read again.
    ///
    /// If the program stops half way, the key file has both keys and everything still decrypts;
    /// the next rotation finishes the job. Other processes (a running server) read the key file
    /// again when it changes, so they stop using the retired key; run a rotation while no secret
    /// is being changed (it is a rare administrator action).
    ///
    /// # Errors
    /// Fails when a secret cannot be unwrapped (the old keys are kept then), when a secret keeps
    /// changing under the rotation ([`StoreError::Contended`]), when the key file cannot be
    /// written, and when the database fails.
    pub async fn rotate_master_key(
        &self,
        keys: &KeyRing,
        now: Timestamp,
    ) -> Result<u64, StoreError> {
        keys.add_key()?;
        let newest = keys.newest()?;
        let mut transaction = self.begin().await?;
        let mut names = Query::select();
        names.column(Columns::Name).from(Columns::Table);
        let names: Vec<String> = transaction
            .fetch_all(&names)
            .await?
            .iter()
            .map(|row| row.get(Columns::Name))
            .collect::<Result<_, _>>()?;
        let mut rewrapped = 0;
        for name in &names {
            let mut done = false;
            for _ in 0..3 {
                let mut select = Query::select();
                select
                    .columns(all_columns())
                    .from(Columns::Table)
                    .and_where(Expr::col(Columns::Name).eq(name.as_str()));
                let Some(row) = transaction.fetch_optional(&select).await? else {
                    done = true;
                    break;
                };
                let secret = read_secret(&row)?;
                if secret.key_id == *newest.id() {
                    done = true;
                    break;
                }
                if rewrap_one(&mut transaction, keys, &newest, &secret, now).await? {
                    rewrapped += 1;
                    done = true;
                    break;
                }
            }
            if !done {
                return Err(StoreError::Contended);
            }
        }
        transaction.commit().await?;
        let in_use = self.key_ids_in_use().await?;
        keys.retire_unused(&in_use)?;
        Ok(rewrapped)
    }

    /// Drops the old master key `id`, which wrapped backups: they cannot be opened any more after
    /// this, wherever their copies lie. A person asks for it on the command line, and holds
    /// `no_backup` from before the backups that need the key were looked for.
    ///
    /// # Errors
    /// [`SecretProblem::UnknownKey`] when the key file does not have the key,
    /// [`SecretProblem::KeyInUse`] for the newest key and for one that wraps a stored secret; and
    /// when the key file or the database fails.
    pub async fn drop_master_key(
        &self,
        keys: &KeyRing,
        id: &TechnicalName,
        no_backup: &NoBackupRunning,
    ) -> Result<(), StoreError> {
        self.may_drop_master_key(keys, id).await?;
        keys.drop_old(id, no_backup)
    }

    /// Whether [`Self::drop_master_key`] may drop the key `id`; nothing is changed.
    ///
    /// # Errors
    /// The refusals of [`Self::drop_master_key`], and when the key file or the database fails.
    pub async fn may_drop_master_key(
        &self,
        keys: &KeyRing,
        id: &TechnicalName,
    ) -> Result<(), StoreError> {
        if keys.get(id)?.is_none() {
            return Err(StoreError::Secret(SecretProblem::UnknownKey));
        }
        if keys.newest()?.id() == id || self.key_ids_in_use().await?.contains(id) {
            return Err(StoreError::Secret(SecretProblem::KeyInUse));
        }
        Ok(())
    }

    /// The IDs of the master keys that wrapped a secret.
    pub(crate) async fn key_ids_in_use(&self) -> Result<Vec<TechnicalName>, StoreError> {
        read_key_ids(&self.fetch_all(&key_ids_select()).await?)
    }
}

/// The query of the IDs of the master keys that wrapped a stored secret, each once: what a
/// rotation keeps and what a backup names in its manifest.
pub(crate) fn key_ids_select() -> SelectStatement {
    let mut select = Query::select();
    select
        .distinct()
        .column(Columns::KeyId)
        .from(Columns::Table);
    select
}

/// The IDs of the rows of [`key_ids_select`].
pub(crate) fn read_key_ids(rows: &[Row]) -> Result<Vec<TechnicalName>, StoreError> {
    rows.iter()
        .map(|row| {
            TechnicalName::new(&row.get::<String>(Columns::KeyId)?)
                .map_err(|_| StoreError::Corrupt("a key ID"))
        })
        .collect()
}

/// `value` sealed as the secret `name`: encrypted with a fresh key of its own, which `master` wraps.
/// The one sealing of a secret; [`write_secret`] stores it.
///
/// # Errors
/// Fails when the system gives no secure random bytes.
pub(crate) fn sealed_secret(
    master: &MasterKey,
    name: &TechnicalName,
    value: &[u8],
    now: Timestamp,
) -> Result<StoredSecret, StoreError> {
    let secret_key = content_key()?;
    let nonce = random_bytes::<NONCE_LENGTH>()?;
    let wrapped = wrap_key(master, KeyUse::Secret(name), &secret_key)?;
    Ok(StoredSecret {
        name: name.clone(),
        key_id: wrapped.key_id,
        wrapped_key: wrapped.wrapped,
        wrapped_nonce: wrapped.nonce,
        nonce: nonce.to_vec(),
        ciphertext: seal(&secret_key, &nonce, &value_context(name), value)?,
        updated_at: now,
    })
}

/// Stores a sealed secret inside a change, replacing the one with the same name.
///
/// # Errors
/// Fails when the database fails.
pub(crate) async fn write_secret(
    transaction: &mut Transaction,
    secret: &StoredSecret,
) -> Result<(), StoreError> {
    let mut delete = Query::delete();
    delete
        .from_table(Columns::Table)
        .and_where(Expr::col(Columns::Name).eq(secret.name.as_str()));
    transaction.execute(&delete).await?;
    let mut insert = Query::insert();
    insert
        .into_table(Columns::Table)
        .columns(all_columns())
        .values([
            Expr::val(secret.name.as_str()),
            Expr::val(secret.key_id.as_str()),
            Expr::val(secret.wrapped_key.clone()),
            Expr::val(secret.wrapped_nonce.clone()),
            Expr::val(secret.nonce.clone()),
            Expr::val(secret.ciphertext.clone()),
            Expr::val(to_micros(secret.updated_at)),
        ])
        .map_err(|_| StoreError::Corrupt("a secret"))?;
    transaction.execute(&insert).await.map(|_| ())
}

/// Wraps the key of `secret` with `newest`, but only if the row is still exactly the one that was
/// read. Returns `false` when it changed in the meantime (a newer value must not be overwritten).
async fn rewrap_one(
    transaction: &mut Transaction,
    keys: &KeyRing,
    newest: &MasterKey,
    secret: &StoredSecret,
    now: Timestamp,
) -> Result<bool, StoreError> {
    let secret_key = key_of(keys, secret)?;
    let wrapped = wrap_key(newest, KeyUse::Secret(&secret.name), &secret_key)?;
    let mut update = Query::update();
    update
        .table(Columns::Table)
        .value(Columns::KeyId, wrapped.key_id.as_str())
        .value(Columns::WrappedKey, wrapped.wrapped)
        .value(Columns::WrappedNonce, wrapped.nonce)
        .value(Columns::UpdatedAt, to_micros(now))
        .and_where(Expr::col(Columns::Name).eq(secret.name.as_str()))
        .and_where(Expr::col(Columns::KeyId).eq(secret.key_id.as_str()))
        .and_where(Expr::col(Columns::WrappedKey).eq(secret.wrapped_key.clone()));
    Ok(transaction.execute(&update).await? == 1)
}

pub(crate) fn all_columns() -> [Columns; 7] {
    [
        Columns::Name,
        Columns::KeyId,
        Columns::WrappedKey,
        Columns::WrappedNonce,
        Columns::Nonce,
        Columns::Ciphertext,
        Columns::UpdatedAt,
    ]
}

fn read_secret(row: &Row) -> Result<StoredSecret, StoreError> {
    let name = |column| {
        TechnicalName::new(&row.get::<String>(column)?)
            .map_err(|_| StoreError::Corrupt("a secret name"))
    };
    Ok(StoredSecret {
        name: name(Columns::Name)?,
        key_id: name(Columns::KeyId)?,
        wrapped_key: row.get(Columns::WrappedKey)?,
        wrapped_nonce: row.get(Columns::WrappedNonce)?,
        nonce: row.get(Columns::Nonce)?,
        ciphertext: row.get(Columns::Ciphertext)?,
        updated_at: row.time(Columns::UpdatedAt)?,
    })
}

#[cfg(test)]
#[path = "tests/secrets.rs"]
mod tests;
