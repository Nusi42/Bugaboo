//! The sight of documents as a condition of a statement (DOC-03, ADR-0051, decision 7): the one
//! place that says which folders and documents a reader's statements read, as `sight.rs` is for
//! issues. Who sees what is decided by `bb-policy` (a [`DocumentSight`] for each project whose
//! documents the reader sees); every statement that lists documents builds on these conditions,
//! so no statement has its own idea of what a person may see. They take a slice of sights: a folder
//! of one project passes one, and document search over every project the reader sees passes one for
//! each project. The columns are named with their tables, so a statement that joins another table
//! with the same names (the versions of a document) reads them right.

use bb_core::document_restriction::DocumentSight;
use sea_query::{Cond, Expr, ExprTrait as _};

use crate::db::StoredId;
use crate::schema::{DocumentRow, FolderRow};

/// A condition that holds nowhere: the reader sees the documents of no project.
fn nowhere() -> Cond {
    Cond::all().add(Expr::val(1).eq(2))
}

/// The condition that a folder (table `document_folder`) is one the reader sees: in a project of
/// `sights`, and none of the folders hidden there.
pub(crate) fn folder_sight_condition(sights: &[DocumentSight]) -> Cond {
    if sights.is_empty() {
        return nowhere();
    }
    sights.iter().fold(Cond::any(), |any, sight| {
        let mut seen = Cond::all()
            .add(Expr::col((FolderRow::Table, FolderRow::Project)).eq(sight.project.stored()));
        if !sight.hidden_folders.is_empty() {
            seen = seen.add(
                Expr::col((FolderRow::Table, FolderRow::Id))
                    .is_not_in(sight.hidden_folders.iter().copied().map(StoredId::stored)),
            );
        }
        any.add(seen)
    })
}

/// The condition that a document (table `document`) is one the reader sees: in a project of
/// `sights`, at the top or in a folder not hidden there, and not hidden itself.
pub(crate) fn document_sight_condition(sights: &[DocumentSight]) -> Cond {
    if sights.is_empty() {
        return nowhere();
    }
    sights.iter().fold(Cond::any(), |any, sight| {
        let mut seen = Cond::all()
            .add(Expr::col((DocumentRow::Table, DocumentRow::Project)).eq(sight.project.stored()));
        if !sight.hidden_folders.is_empty() {
            seen = seen.add(
                Cond::any()
                    .add(Expr::col((DocumentRow::Table, DocumentRow::Folder)).is_null())
                    .add(
                        Expr::col((DocumentRow::Table, DocumentRow::Folder))
                            .is_not_in(sight.hidden_folders.iter().copied().map(StoredId::stored)),
                    ),
            );
        }
        if !sight.hidden_documents.is_empty() {
            seen = seen.add(
                Expr::col((DocumentRow::Table, DocumentRow::Id))
                    .is_not_in(sight.hidden_documents.iter().copied().map(StoredId::stored)),
            );
        }
        any.add(seen)
    })
}
