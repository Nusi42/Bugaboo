//! The tables of the full-text search (ADR-0016, amendments M5 and 2026-12-04).

use super::{Iden, StoredTable};

/// One text of an issue, a folder or a document that a search may look into, with its prepared
/// words: exactly one of `issue`, `folder`, `document` and `content` is named. On SQLite a table
/// `text_index_fts` (FTS5) follows it, on PostgreSQL the column `words_tsv` does; both are made by
/// the migration and read only by the search port (`text_index::port`).
#[derive(Clone, Copy, Iden)]
pub(crate) enum TextIndexRow {
    #[iden = "text_index"]
    Table,
    Id,
    Issue,
    Folder,
    Document,
    Content,
    Source,
    SourceRef,
    Words,
}

/// The extras of the full-text search that exist on one database only.
#[derive(Clone, Copy, Iden)]
pub(crate) enum TextIndexExtra {
    /// The FTS5 table that follows `text_index` (SQLite).
    #[iden = "text_index_fts"]
    Fts,
    /// The `tsvector` column made from `words` (PostgreSQL).
    #[iden = "words_tsv"]
    WordsTsv,
}

/// The text inside a stored file, read once by the child process for search (DOC-05): kept by the
/// hash of the content, gone with its file.
#[derive(Clone, Copy, Iden)]
pub(crate) enum FileTextRow {
    #[iden = "file_text"]
    Table,
    Hash,
    Text,
    ReadAt,
}

stored_tables! {
    TextIndexRow => bb_core::text_index::IndexedText {
        Id => id,
        Issue => issue,
        Folder => folder,
        Document => document,
        Content => content,
        Source => source,
        SourceRef => source_ref,
        Words => words,
    },
    FileTextRow => bb_core::text_index::FileText {
        Hash => hash,
        Text => text,
        ReadAt => read_at,
    },
}
