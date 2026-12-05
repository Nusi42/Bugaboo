//! The tables of the documents of a project (DOC-01, DOC-02, ADR-0051).

use super::{Iden, StoredTable};

/// The folders of the documents of the projects. The people who made and changed one have no
/// reference: a removed person leaves a tombstone (PRIV-04).
#[derive(Clone, Copy, Iden)]
pub(crate) enum FolderRow {
    #[iden = "document_folder"]
    Table,
    Id,
    Address,
    Project,
    Parent,
    Name,
    MadeBy,
    MadeAt,
    ChangedBy,
    ChangedAt,
    DeletedAt,
    DeletedWith,
    Version,
}

/// The documents of the projects: pages and files.
#[derive(Clone, Copy, Iden)]
pub(crate) enum DocumentRow {
    #[iden = "document"]
    Table,
    Id,
    Address,
    Project,
    Folder,
    Kind,
    Name,
    MadeBy,
    MadeAt,
    ChangedBy,
    ChangedAt,
    DeletedAt,
    DeletedWith,
    Version,
}

/// The versions of the documents: the Markdown of a page or the stored file of a file, with its
/// author, time and change note.
#[derive(Clone, Copy, Iden)]
pub(crate) enum DocumentVersionRow {
    #[iden = "document_version"]
    Table,
    Id,
    Document,
    RecordVersion,
    Author,
    SavedAt,
    Note,
    Text,
    File,
    FileName,
    Preview,
}

stored_tables! {
    FolderRow => bb_core::document::Folder {
        Id => id,
        Address => address,
        Project => project,
        Parent => parent,
        Name => name,
        MadeBy => made_by,
        MadeAt => made_at,
        ChangedBy => changed_by,
        ChangedAt => changed_at,
        DeletedAt => deleted_at,
        DeletedWith => deleted_with,
        Version => version,
    },
    DocumentRow => bb_core::document::Document {
        Id => id,
        Address => address,
        Project => project,
        Folder => folder,
        Kind => kind,
        Name => name,
        MadeBy => made_by,
        MadeAt => made_at,
        ChangedBy => changed_by,
        ChangedAt => changed_at,
        DeletedAt => deleted_at,
        DeletedWith => deleted_with,
        Version => version,
    },
    DocumentVersionRow => bb_core::document::DocumentVersion {
        Id => id,
        Document => document,
        RecordVersion => record_version,
        Author => author,
        SavedAt => saved_at,
        Note => note,
        Text => text,
        File => file,
        FileName => file_name,
        Preview => preview,
    },
}
