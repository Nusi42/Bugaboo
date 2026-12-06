//! Step 9 of the evaluation, *Visibility*, for documents (DOC-03, ADR-0051, decisions 6 and 7,
//! architecture §7): a person sees a document of a project when they hold *See documents* there
//! **and** are in one of the groups of every restricted folder above it and of the document itself.
//! A restriction narrows only: without *See documents* no group gives anything.
//!
//! This is the one rule of sight of documents. It gives a [`DocumentSight`], the folders and
//! documents the reader does not see; `bb-store` turns that into the one condition of every
//! statement that reads documents, and the use cases ask it for one folder or document. The rule of
//! groups is written so that restricted issues (SEC-05) can use it.

use std::collections::{BTreeSet, HashMap};

use bb_core::document::FolderTree;
use bb_core::document_restriction::{DocumentSight, Restricted, Restriction};
use bb_core::id::{FolderId, GroupId};

use crate::catalogue::Permission;
use crate::evaluate::Evaluation;

/// Who reads the documents: a person, or AI on a person's behalf (the assistant, an AI app, an
/// agent), from which a restricted folder kept from AI is hidden as well (AI-03).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentReader {
    /// A person, or a script with their access key.
    Person,
    /// AI reading for a person.
    Ai,
}

/// Whether a reader in `groups` passes `restriction`: they are in one of its groups, and AI never
/// passes a folder kept from AI.
fn passes(restriction: &Restriction, groups: &BTreeSet<GroupId>, reader: DocumentReader) -> bool {
    let kept = reader == DocumentReader::Ai && restriction.kept_from_ai;
    !kept && !restriction.groups.is_disjoint(groups)
}

/// The folders of `tree` inside each folder, one step down.
fn children(tree: &FolderTree) -> HashMap<FolderId, Vec<FolderId>> {
    let mut children: HashMap<FolderId, Vec<FolderId>> = HashMap::new();
    for (folder, parent) in tree {
        if let Some(parent) = parent {
            children.entry(*parent).or_default().push(*folder);
        }
    }
    children
}

impl Evaluation {
    /// Whether the person sees the documents of the project of this evaluation at all: *See
    /// documents* there, before any restriction narrows it.
    #[must_use]
    pub fn sees_documents(&self) -> bool {
        self.place.project().is_some() && self.allows(Permission::SeeDocuments)
    }

    /// What the person sees of the documents of the project of this evaluation, when they hold
    /// *See documents* there; none otherwise (also at the organization). `groups` are the groups
    /// the person is in, `tree` where every folder of the project sits (those in the trash too) and
    /// `restrictions` the restricted folders and documents of the project.
    #[must_use]
    pub fn document_sight(
        &self,
        groups: &BTreeSet<GroupId>,
        tree: &FolderTree,
        restrictions: &[Restriction],
        reader: DocumentReader,
    ) -> Option<DocumentSight> {
        if !self.sees_documents() {
            return None;
        }
        let project = self.place.project()?;
        let failed = |restriction: &&Restriction| {
            restriction.project == project && !passes(restriction, groups, reader)
        };
        let below = children(tree);
        let mut hidden_folders = BTreeSet::new();
        let mut waiting: Vec<FolderId> = restrictions
            .iter()
            .filter(failed)
            .filter_map(|restriction| restriction.on.folder())
            .collect();
        while let Some(folder) = waiting.pop() {
            if hidden_folders.insert(folder) {
                waiting.extend(below.get(&folder).into_iter().flatten().copied());
            }
        }
        let hidden_documents = restrictions
            .iter()
            .filter(failed)
            .filter_map(|restriction| restriction.on.document())
            .collect();
        Some(DocumentSight {
            project,
            hidden_folders,
            hidden_documents,
        })
    }
}

/// The restrictions of the restricted folders from `parent` (none: the top) up, nearest first:
/// what holds for a folder or a document that sits in `parent`.
fn restrictions_above<'a>(
    tree: &FolderTree,
    restrictions: &'a [Restriction],
    parent: Option<FolderId>,
) -> Vec<&'a Restriction> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    let mut at = parent;
    while let Some(folder) = at {
        // A broken tree with a circle stops the walk, as `is_inside` does.
        if !seen.insert(folder) {
            break;
        }
        found.extend(
            restrictions
                .iter()
                .find(|restriction| restriction.on == Restricted::Folder(folder)),
        );
        at = tree.get(&folder).copied().flatten();
    }
    found
}

/// The groups a folder or a document in `parent` (none: at the top) may be restricted to: only the
/// groups that every restricted folder above it has, so a restriction inside a restricted folder
/// narrows it and never widens it (ADR-0051, decision 6). None when no folder above is restricted:
/// any group may be chosen.
#[must_use]
pub fn groups_allowed_at(
    tree: &FolderTree,
    restrictions: &[Restriction],
    parent: Option<FolderId>,
) -> Option<BTreeSet<GroupId>> {
    restrictions_above(tree, restrictions, parent)
        .into_iter()
        .map(|restriction| restriction.groups.clone())
        .reduce(|allowed, groups| allowed.intersection(&groups).copied().collect())
}

/// Whether moving a folder or a document from `from` to `to` (each a folder, none: the top) leaves
/// behind a restriction that held for it: a restricted folder above the old place that is not above
/// the new one. Such a move shows it to more people, so it needs *Decide who has which role*
/// (ADR-0051, decision 6).
#[must_use]
pub fn move_lifts_a_restriction(
    tree: &FolderTree,
    restrictions: &[Restriction],
    from: Option<FolderId>,
    to: Option<FolderId>,
) -> bool {
    let kept: Vec<Restricted> = restrictions_above(tree, restrictions, to)
        .into_iter()
        .map(|restriction| restriction.on)
        .collect();
    restrictions_above(tree, restrictions, from)
        .into_iter()
        .any(|restriction| !kept.contains(&restriction.on))
}

/// Whether a folder or a document in `parent` may be restricted to `groups`: they are among the
/// groups of every restricted folder above it ([`groups_allowed_at`]).
#[must_use]
pub fn may_restrict(
    tree: &FolderTree,
    restrictions: &[Restriction],
    parent: Option<FolderId>,
    groups: &BTreeSet<GroupId>,
) -> bool {
    groups_allowed_at(tree, restrictions, parent).is_none_or(|allowed| groups.is_subset(&allowed))
}
