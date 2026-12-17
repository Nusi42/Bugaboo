//! That the master keys were exported (SEC-20, migration 88): which of them, by their IDs, and when
//! last. It is what Bugaboo remembers of `bugaboo keys export`, never where the copy went. Without
//! the key files nobody opens an encrypted backup, so the encryption is switched on only when the
//! newest key was exported, and the page *Backups* says it when it was not.

use jiff::Timestamp;

use crate::personal::Entity;
use crate::technical::TechnicalName;

/// The migration that made the table of the exported keys and wrote down, for an installation
/// with people in it, that its backups are not encrypted until somebody switches it on. A
/// database without it was never asked, so its backups are made as they always were.
pub const ENCRYPTION_MIGRATION: i64 = 88;

/// One master key that was exported.
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct KeyExport {
    /// The ID of the master key, like `k1`.
    #[not_personal]
    pub key_id: TechnicalName,
    /// When it was exported last.
    #[not_personal]
    pub exported_at: Timestamp,
}
