//! The index of the full-text search (ADR-0016, amendments M5 and 2026-12-04): the port that
//! matches words ([`port`]), the rows it reads, and keeping them ([`write`] for issues,
//! [`documents`] for folders and documents).

mod adapter;
mod documents;
mod port;
mod write;

pub(crate) use documents::{documents_with_file, reindex_documents};

pub use port::{
    TextOwner, TextScope, TextSearch, row_has_word, text_issues, text_of_issue, text_owners,
    text_rows_up_to,
};
#[cfg(any(test, feature = "testing"))]
pub use write::index_text;
pub(crate) use write::{compact_text_index, forget_comments, reindex_issues};

#[cfg(test)]
pub(crate) mod tests;
