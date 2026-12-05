//! The table of the virus check of stored files (ATT-05, ADR-0052).

use super::{Iden, StoredTable};

/// The check of one stored content: kept by its hash, gone with its file.
#[derive(Clone, Copy, Iden)]
pub(crate) enum FileCheckRow {
    #[iden = "file_check"]
    Table,
    Hash,
    State,
    CheckedAt,
    Scanner,
    Finding,
    Problem,
    FailingSince,
}

stored_tables! {
    FileCheckRow => bb_core::file_check::FileCheck {
        Hash => hash,
        State => state,
        CheckedAt => checked_at,
        Scanner => scanner,
        Finding => finding,
        Problem => problem,
        FailingSince => failing_since,
    },
}
