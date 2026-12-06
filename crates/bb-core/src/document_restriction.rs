//! *Restricted* folders and documents (DOC-03, ADR-0051, decisions 6 and 7): a folder or a document
//! narrowed to chosen groups, and what one reader sees of the documents of one project.
//!
//! The records are defined here once; the rule that decides who sees what is `bb-policy`'s
//! (`documents.rs`, step 9 of the evaluation), which makes a [`DocumentSight`], and the one
//! condition of the statements that read documents is `bb-store`'s (`document_sight.rs`), built from
//! it. A restriction names groups, never people (PRIV-04): who set it is in its event and the
//! security log.

use std::collections::BTreeSet;

use crate::document::{Document, Folder};
use crate::id::{DocumentId, FolderId, GroupId, ProjectId};
use crate::personal::{Entity, NotPersonal};

/// The most groups one folder or document may be restricted to: a restriction is a short list of
/// groups, and a request holds no more.
pub const RESTRICTION_GROUPS_MAX: usize = 50;

/// The folder or the document a restriction is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Restricted {
    /// A folder, with everything inside it at any depth.
    Folder(FolderId),
    /// A page or a file.
    Document(DocumentId),
}

// The ID of a folder or a document, nothing a person wrote.
impl NotPersonal for Restricted {}

impl Restricted {
    /// The folder, when it is one.
    #[must_use]
    pub const fn folder(self) -> Option<FolderId> {
        match self {
            Self::Folder(folder) => Some(folder),
            Self::Document(_) => None,
        }
    }

    /// The document, when it is one.
    #[must_use]
    pub const fn document(self) -> Option<DocumentId> {
        match self {
            Self::Folder(_) => None,
            Self::Document(document) => Some(document),
        }
    }
}

/// A restricted folder or document: only the people in one of its groups, among those who may see
/// the project's documents, see it and what is inside (ADR-0051, decision 6). It is stored as a
/// [`RestrictionRecord`] with a [`RestrictionGroup`] for each of its groups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restriction {
    /// The folder or document.
    pub on: Restricted,
    /// The project it belongs to.
    pub project: ProjectId,
    /// The groups whose people may see it; never empty (removing the last group removes the
    /// restriction).
    pub groups: BTreeSet<GroupId>,
    /// Whether a restricted folder is also kept from AI, as a project can be (AI-03); never for a
    /// document.
    pub kept_from_ai: bool,
}

/// A restricted folder or document as it is stored, without its groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Entity)]
pub struct RestrictionRecord {
    /// The folder or document.
    #[not_personal]
    pub on: Restricted,
    /// The project it belongs to.
    #[not_personal]
    pub project: ProjectId,
    /// Whether a restricted folder is also kept from AI (AI-03); never for a document.
    #[not_personal]
    pub kept_from_ai: bool,
}

/// One group of a restricted folder or document, as it is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Entity)]
pub struct RestrictionGroup {
    /// The folder or document.
    #[not_personal]
    pub on: Restricted,
    /// The group.
    #[not_personal]
    pub group: GroupId,
}

/// What one reader sees of the documents of one project, decided by `bb-policy` (the reader holds
/// *See documents* there): every folder and document except the hidden ones. A folder is hidden
/// when it or a folder above it is restricted to groups the reader is in none of; a document when
/// its folder is hidden or it is itself restricted so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentSight {
    /// The project.
    pub project: ProjectId,
    /// The folders the reader does not see, with every folder inside them.
    pub hidden_folders: BTreeSet<FolderId>,
    /// The documents the reader does not see for their own restriction (those in a hidden folder
    /// are hidden by it).
    pub hidden_documents: BTreeSet<DocumentId>,
}

impl DocumentSight {
    /// Whether the reader sees what sits in `folder` (none: the top), as far as the folders go.
    #[must_use]
    pub fn sees_in(&self, folder: Option<FolderId>) -> bool {
        folder.is_none_or(|folder| !self.hidden_folders.contains(&folder))
    }

    /// Whether the reader sees the folder.
    #[must_use]
    pub fn sees_folder(&self, folder: &Folder) -> bool {
        folder.project == self.project && !self.hidden_folders.contains(&folder.id)
    }

    /// Whether the reader sees the document.
    #[must_use]
    pub fn sees_document(&self, document: &Document) -> bool {
        document.project == self.project
            && self.sees_in(document.folder)
            && !self.hidden_documents.contains(&document.id)
    }

    /// Whether nothing of the project is hidden from the reader.
    #[must_use]
    pub fn hides_nothing(&self) -> bool {
        self.hidden_folders.is_empty() && self.hidden_documents.is_empty()
    }
}
