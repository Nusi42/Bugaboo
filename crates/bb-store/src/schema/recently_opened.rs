//! The table of what a person opened last (CFG-03, ADR-0050, decision 6).

use super::{Iden, StoredTable};

/// The last issues and documents each person opened.
#[derive(Clone, Copy, Iden)]
pub(crate) enum OpenedRow {
    #[iden = "recently_opened"]
    Table,
    Person,
    Kind,
    Target,
    OpenedAt,
}

stored_tables! {
    OpenedRow => bb_core::recently_opened::Opened {
        Person => person,
        Kind => kind,
        Target => target,
        OpenedAt => opened_at,
    },
}
