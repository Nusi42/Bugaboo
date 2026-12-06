//! Who sees which documents of a project (DOC-03, ADR-0051, decisions 6 and 7): *See documents* in
//! the project, and one group of every restricted folder above a document and of the document
//! itself. A restriction narrows only.

use std::collections::{BTreeSet, HashMap};

use bb_core::document::{Document, EntryKind, FolderTree};
use bb_core::document_restriction::{Restricted, Restriction};
use bb_core::id::{DocumentId, FolderId, GroupId, ProjectId, SequentialIds, UserId};
use bb_policy::{
    DocumentReader, Permission, StartingRole, groups_allowed_at, may_restrict,
    move_lifts_a_restriction,
};
use proptest::prelude::*;

use crate::common::World;

/// A world where the person holds a starting role on the project WEB.
fn with(role: StartingRole) -> World {
    let mut world = World::new();
    let id = world.role(role.code(), &role.permissions());
    world.give(id, world.web);
    world
}

fn document(project: ProjectId, id: DocumentId, folder: Option<FolderId>) -> Document {
    let at = jiff::Timestamp::UNIX_EPOCH;
    let person = UserId::from_random([1; 16]);
    Document {
        id,
        address: bb_core::document::DocumentAddress::from_random([2; 16]),
        project,
        folder,
        kind: EntryKind::Page,
        name: "Page".to_owned(),
        made_by: person,
        made_at: at,
        changed_by: person,
        changed_at: at,
        deleted_at: None,
        deleted_with: None,
        version: 1,
    }
}

fn restriction(project: ProjectId, on: Restricted, groups: &[GroupId]) -> Restriction {
    Restriction {
        on,
        project,
        groups: groups.iter().copied().collect(),
        kept_from_ai: false,
    }
}

/// A folder `top` with `middle` inside and `low` inside that, and a folder `beside` at the top.
struct Tree {
    top: FolderId,
    middle: FolderId,
    low: FolderId,
    beside: FolderId,
    folders: FolderTree,
    ids: SequentialIds,
}

fn tree() -> Tree {
    let mut ids = SequentialIds::default();
    let mut folder = || FolderId::generate(&mut ids).unwrap();
    let (top, middle, low, beside) = (folder(), folder(), folder(), folder());
    Tree {
        top,
        middle,
        low,
        beside,
        folders: FolderTree::from([
            (top, None),
            (middle, Some(top)),
            (low, Some(middle)),
            (beside, None),
        ]),
        ids,
    }
}

#[test]
fn doc_03_a_restriction_narrows_and_never_gives_more_than_the_project() {
    let mut tree = tree();
    let page = DocumentId::generate(&mut tree.ids).unwrap();
    // A member of the group with *See documents*: sees the restricted folder and what is inside.
    let mut world = with(StartingRole::Viewer);
    let group = world.group();
    let other = world.group();
    let restricted = [restriction(
        world.web,
        Restricted::Folder(tree.top),
        &[group],
    )];
    let held = world.at(world.web);
    let sight = held
        .document_sight(
            &BTreeSet::from([group]),
            &tree.folders,
            &restricted,
            DocumentReader::Person,
        )
        .unwrap();
    assert!(sight.sees_document(&document(world.web, page, Some(tree.low))));
    // Outside every group of the restriction: nothing inside it, at any depth; the rest stays.
    let outside = held
        .document_sight(
            &BTreeSet::from([other]),
            &tree.folders,
            &restricted,
            DocumentReader::Person,
        )
        .unwrap();
    for folder in [tree.top, tree.middle, tree.low] {
        assert!(!outside.sees_in(Some(folder)));
        assert!(!outside.sees_document(&document(world.web, page, Some(folder))));
    }
    assert!(outside.sees_in(Some(tree.beside)));
    assert!(outside.sees_document(&document(world.web, page, None)));
    // In the group but without *See documents* (HR): the group gives nothing.
    let hr = with(StartingRole::Hr);
    assert!(!hr.at(hr.web).allows(Permission::SeeDocuments));
    assert_eq!(
        hr.at(hr.web).document_sight(
            &BTreeSet::from([group]),
            &tree.folders,
            &restricted,
            DocumentReader::Person,
        ),
        None
    );
    // Nor in a project the person does not see.
    assert_eq!(
        world.at(world.other).document_sight(
            &BTreeSet::from([group]),
            &tree.folders,
            &restricted,
            DocumentReader::Person,
        ),
        None
    );
}

#[test]
fn doc_03_a_restricted_document_is_hidden_on_its_own_and_every_restriction_above_counts() {
    let mut tree = tree();
    let page = DocumentId::generate(&mut tree.ids).unwrap();
    let mut world = with(StartingRole::TeamMember);
    let (design, legal) = (world.group(), world.group());
    let restricted = [
        restriction(world.web, Restricted::Folder(tree.top), &[design, legal]),
        restriction(world.web, Restricted::Folder(tree.middle), &[design]),
        restriction(world.web, Restricted::Document(page), &[legal]),
    ];
    let held = world.at(world.web);
    let sight = |groups: &[GroupId]| {
        held.document_sight(
            &groups.iter().copied().collect(),
            &tree.folders,
            &restricted,
            DocumentReader::Person,
        )
        .unwrap()
    };
    // Legal passes the top but not the middle; design passes both folders but not the page.
    let legal_only = sight(&[legal]);
    assert!(legal_only.sees_in(Some(tree.top)));
    assert!(!legal_only.sees_in(Some(tree.middle)));
    assert!(legal_only.sees_document(&document(world.web, page, Some(tree.top))));
    let design_only = sight(&[design]);
    assert!(design_only.sees_in(Some(tree.low)));
    assert!(!design_only.sees_document(&document(world.web, page, Some(tree.top))));
    // Moved into the middle, the page needs both: one who failed either restriction sees nothing.
    let both = sight(&[design, legal]);
    assert!(both.sees_document(&document(world.web, page, Some(tree.middle))));
    assert!(!legal_only.sees_document(&document(world.web, page, Some(tree.middle))));
    assert!(!design_only.sees_document(&document(world.web, page, Some(tree.middle))));
}

#[test]
fn doc_03_a_sub_folder_may_narrow_its_folders_groups_and_not_widen_them() {
    let tree = tree();
    let mut world = World::new();
    let (design, legal, sales) = (world.group(), world.group(), world.group());
    let restricted = [
        restriction(world.web, Restricted::Folder(tree.top), &[design, legal]),
        restriction(world.web, Restricted::Folder(tree.middle), &[design]),
    ];
    // At the top anything goes; inside the top only its groups; inside the middle only design.
    assert_eq!(groups_allowed_at(&tree.folders, &restricted, None), None);
    assert!(may_restrict(
        &tree.folders,
        &restricted,
        None,
        &BTreeSet::from([sales])
    ));
    assert!(may_restrict(
        &tree.folders,
        &restricted,
        Some(tree.top),
        &BTreeSet::from([legal])
    ));
    assert!(!may_restrict(
        &tree.folders,
        &restricted,
        Some(tree.top),
        &BTreeSet::from([legal, sales])
    ));
    assert!(!may_restrict(
        &tree.folders,
        &restricted,
        Some(tree.low),
        &BTreeSet::from([legal])
    ));
    assert_eq!(
        groups_allowed_at(&tree.folders, &restricted, Some(tree.low)),
        Some(BTreeSet::from([design]))
    );
}

#[test]
fn doc_03_a_move_that_leaves_a_restricted_folder_lifts_its_restriction() {
    let tree = tree();
    let mut world = World::new();
    let design = world.group();
    let restricted = [restriction(
        world.web,
        Restricted::Folder(tree.middle),
        &[design],
    )];
    let lifts = |from, to| move_lifts_a_restriction(&tree.folders, &restricted, from, to);
    // Out of the middle, to the top or beside it: the restriction no longer holds.
    assert!(lifts(Some(tree.low), None));
    assert!(lifts(Some(tree.middle), Some(tree.top)));
    assert!(lifts(Some(tree.low), Some(tree.beside)));
    // Inside the middle, or into it: nothing is lifted.
    assert!(!lifts(Some(tree.middle), Some(tree.low)));
    assert!(!lifts(None, Some(tree.middle)));
    assert!(!lifts(Some(tree.top), Some(tree.beside)));
}

#[test]
fn doc_03_a_restricted_folder_kept_from_ai_is_never_given_to_the_assistant() {
    let tree = tree();
    let mut world = with(StartingRole::Administrator);
    let group = world.group();
    let mut kept = restriction(world.web, Restricted::Folder(tree.middle), &[group]);
    kept.kept_from_ai = true;
    let held = world.at(world.web);
    let groups = BTreeSet::from([group]);
    let person = held
        .document_sight(
            &groups,
            &tree.folders,
            std::slice::from_ref(&kept),
            DocumentReader::Person,
        )
        .unwrap();
    assert!(person.sees_in(Some(tree.low)));
    let ai = held
        .document_sight(
            &groups,
            &tree.folders,
            std::slice::from_ref(&kept),
            DocumentReader::Ai,
        )
        .unwrap();
    assert!(ai.sees_in(Some(tree.top)));
    assert!(!ai.sees_in(Some(tree.middle)));
    assert!(!ai.sees_in(Some(tree.low)));
}

/// The parent of each folder by its place, the restrictions (a folder and its groups), and the
/// groups of the reader.
type Case = (Vec<Option<usize>>, Vec<(usize, Vec<u8>)>, Vec<u8>);

/// A random tree of folders (each folder's parent is an earlier folder or the top), random
/// restrictions and the groups of a reader.
fn case() -> impl Strategy<Value = Case> {
    (1..12_usize).prop_flat_map(|size| {
        let parents = (0..size)
            .map(|at| {
                if at == 0 {
                    Just(None).boxed()
                } else {
                    prop::option::of(0..at).boxed()
                }
            })
            .collect::<Vec<_>>();
        let restrictions =
            prop::collection::vec((0..size, prop::collection::vec(0..4_u8, 1..3)), 0..5);
        (parents, restrictions, prop::collection::vec(0..4_u8, 0..3))
    })
}

proptest! {
    /// The sight is the rule written plainly: a folder is seen when, walking up from it, every
    /// restricted folder met shares a group with the reader.
    #[test]
    fn doc_03_a_folder_is_seen_only_through_every_restriction_above_it(
        (parents, restricted, held) in case()
    ) {
        let mut world = with(StartingRole::Viewer);
        let groups: Vec<GroupId> = (0..4).map(|_| world.group()).collect();
        let mut ids = SequentialIds::default();
        let folders: Vec<FolderId> = parents
            .iter()
            .map(|_| FolderId::generate(&mut ids).unwrap())
            .collect();
        let tree: FolderTree = parents
            .iter()
            .enumerate()
            .map(|(at, parent)| (folders[at], parent.map(|parent| folders[parent])))
            .collect();
        let mut rows: HashMap<usize, BTreeSet<GroupId>> = HashMap::new();
        for (at, chosen) in &restricted {
            rows.entry(*at)
                .or_default()
                .extend(chosen.iter().map(|group| groups[usize::from(*group)]));
        }
        let restrictions: Vec<Restriction> = rows
            .iter()
            .map(|(at, chosen)| Restriction {
                on: Restricted::Folder(folders[*at]),
                project: world.web,
                groups: chosen.clone(),
                kept_from_ai: false,
            })
            .collect();
        let reader: BTreeSet<GroupId> =
            held.iter().map(|group| groups[usize::from(*group)]).collect();
        let sight = world
            .at(world.web)
            .document_sight(&reader, &tree, &restrictions, DocumentReader::Person)
            .unwrap();
        for (at, folder) in folders.iter().enumerate() {
            let mut walk = Some(at);
            let mut seen = true;
            while let Some(here) = walk {
                if let Some(chosen) = rows.get(&here) {
                    seen &= !chosen.is_disjoint(&reader);
                }
                walk = parents[here];
            }
            prop_assert_eq!(sight.sees_in(Some(*folder)), seen);
        }
    }
}
