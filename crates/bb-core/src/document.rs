//! The documents of a project (DOC-01, DOC-02, DOC-08, ADR-0051): folders nested to any depth, and
//! documents, each a page written in Bugaboo or an uploaded file, with a version for every save of
//! a page and every upload of a file.
//!
//! The records, their limits, the rule of their names, the random address and the rules of the tree
//! (a folder never moves into itself, a delete takes what a folder holds) are defined here once; the
//! use cases, the store and the API read them from here.

pub mod links;
pub mod ready_made;

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::str::FromStr;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::files::{PreviewStatus, clean_file_name};
use crate::id::{DocumentId, DocumentVersionId, FolderId, ProjectId, UserId};
use crate::personal::Entity;
use crate::security_log::Digest;
use crate::text::{CROCKFORD, crockford_code};

mod file_lock;
pub use file_lock::{FILE_LOCK_DAYS, FileLock, FileLockNote};

/// The most documents a project holds outside the trash (ADR-0051, decision 1), counted inside the
/// change that adds one, under the lock of the project's documents.
pub const DOCUMENTS_PER_PROJECT_MAX: usize = 10_000;

/// The most folders and documents one folder (or the top of a project's documents) holds outside
/// the trash, so the read of a folder is one page (ADR-0051, decision 1).
pub const FOLDER_CHILDREN_MAX: usize = 1_000;

/// The longest *Change note* of a version, in characters (ADR-0051, decision 4).
pub const CHANGE_NOTE_MAX: usize = 500;

/// The symbols of the random address of a folder or a document: 40 bits, so a clash among the
/// documents of a project is rare, and a clash is drawn again.
pub const ADDRESS_LENGTH: usize = 8;

/// The part of a document that is edited under an edit lock: the text of a page (ADR-0019,
/// amendment 2026-12-04).
pub const PAGE_PART: &str = "page";

words! {
    /// What one entry of a project's *Documents* is (ADR-0051, decision 1). A folder holds the
    /// others; a document is a page or a file.
    pub enum EntryKind {
        /// A folder: a named place that holds pages, files and other folders.
        Folder => "folder",
        /// A page: Markdown written in Bugaboo.
        Page => "page",
        /// A file: an upload of `bb-files`.
        File => "file",
    }
}

words_in_api!(EntryKind, "What an entry of a project's Documents is.");

impl EntryKind {
    /// Whether the entry is a document (a page or a file), not a folder.
    #[must_use]
    pub const fn is_document(self) -> bool {
        !matches!(self, Self::Folder)
    }
}

/// The text is not the address of a folder or a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidAddress;

impl fmt::Display for InvalidAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the address of a document is {ADDRESS_LENGTH} capital letters and digits without I, L, O and U"
        )
    }
}

impl std::error::Error for InvalidAddress {}

/// The random short ID of a folder or a document, the part of its address that counts
/// (`/p/WEB/docs/K7Q2XM4T/login-flow`, ADR-0051, decision 2): a rename or a move keeps it, and it
/// counts nothing (PRIV-13). Unique among the folders and documents of a project.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DocumentAddress(String);

impl DocumentAddress {
    /// The address made from 16 random bytes (the first [`ADDRESS_LENGTH`] are used).
    #[must_use]
    pub fn from_random(random: [u8; 16]) -> Self {
        Self(crockford_code(random, ADDRESS_LENGTH))
    }

    /// The address as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for DocumentAddress {
    type Err = InvalidAddress;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let fine = text.len() == ADDRESS_LENGTH && text.bytes().all(|b| CROCKFORD.contains(&b));
        if fine {
            Ok(Self(text.to_owned()))
        } else {
            Err(InvalidAddress)
        }
    }
}

impl TryFrom<String> for DocumentAddress {
    type Error = InvalidAddress;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<DocumentAddress> for String {
    fn from(address: DocumentAddress) -> Self {
        address.0
    }
}

impl crate::personal::NotPersonal for DocumentAddress {}

impl fmt::Display for DocumentAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The name of a folder or a document as it is kept: a file name (`clean_file_name`: no control or
/// invisible characters, no dots or spaces at its end, at most 255 characters), and nothing that
/// rule would cut away, so a name holds no `/` or `\` and is the same when the file is downloaded.
/// `None` for a text that cannot be a name.
#[must_use]
pub fn clean_document_name(sent: &str) -> Option<String> {
    clean_file_name(sent).filter(|name| name == sent.trim())
}

/// The *Change note* of a version as it is kept: trimmed, none when nothing is left, at most
/// [`CHANGE_NOTE_MAX`] characters with no control characters but line breaks. `Err` for a note
/// that cannot be one.
///
/// # Errors
/// [`InvalidNote`] for a note that is too long or holds a control character.
pub fn clean_change_note(sent: Option<&str>) -> Result<Option<String>, InvalidNote> {
    let Some(note) = sent.map(str::trim).filter(|note| !note.is_empty()) else {
        return Ok(None);
    };
    let fine = note.chars().count() <= CHANGE_NOTE_MAX
        && !note.chars().any(|c| c.is_control() && c != '\n');
    fine.then(|| Some(note.to_owned())).ok_or(InvalidNote)
}

/// The text is not a *Change note*.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidNote;

/// A folder of a project's documents (ADR-0051, decision 1).
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct Folder {
    /// The ID of the folder.
    #[not_personal]
    pub id: FolderId,
    /// Its random address, unique in the project.
    #[not_personal]
    pub address: DocumentAddress,
    /// The project it belongs to.
    #[not_personal]
    pub project: ProjectId,
    /// The folder it sits in; none at the top of the project's documents.
    #[not_personal]
    pub parent: Option<FolderId>,
    /// What it is called, unique among its siblings. Free text that could name a person.
    #[personal(category = "content", basis = "legitimate_interests")]
    pub name: String,
    /// Who made it.
    #[personal(category = "activity", basis = "contract")]
    #[person(author)]
    pub made_by: UserId,
    /// When it was made.
    #[not_personal]
    pub made_at: Timestamp,
    /// Who changed it last.
    #[personal(category = "activity", basis = "contract")]
    #[person(actor)]
    pub changed_by: UserId,
    /// When it was changed last.
    #[not_personal]
    pub changed_at: Timestamp,
    /// When it went into the trash, while it is there.
    #[not_personal]
    pub deleted_at: Option<Timestamp>,
    /// The folder whose delete took it into the trash with it; none when it was deleted on its own
    /// (or is not in the trash). Restoring that folder brings it back.
    #[not_personal]
    pub deleted_with: Option<FolderId>,
    /// Counts up with every change, for the check that nobody changed it meanwhile (ADR-0019).
    #[not_personal]
    pub version: i64,
}

/// A document of a project: a page or a file (ADR-0051, decision 1). What it holds is its newest
/// [`DocumentVersion`].
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct Document {
    /// The ID of the document: the record of its events and of the edit lock of a page.
    #[not_personal]
    pub id: DocumentId,
    /// Its random address, unique in the project.
    #[not_personal]
    pub address: DocumentAddress,
    /// The project it belongs to.
    #[not_personal]
    pub project: ProjectId,
    /// The folder it sits in; none at the top of the project's documents.
    #[not_personal]
    pub folder: Option<FolderId>,
    /// A page or a file, never a folder.
    #[not_personal]
    pub kind: EntryKind,
    /// What it is called, unique among its siblings. Free text that could name a person.
    #[personal(category = "content", basis = "legitimate_interests")]
    pub name: String,
    /// Who made it.
    #[personal(category = "activity", basis = "contract")]
    #[person(author)]
    pub made_by: UserId,
    /// When it was made.
    #[not_personal]
    pub made_at: Timestamp,
    /// Who changed it last (a rename, a move, a new version).
    #[personal(category = "activity", basis = "contract")]
    #[person(actor)]
    pub changed_by: UserId,
    /// When it was changed last.
    #[not_personal]
    pub changed_at: Timestamp,
    /// When it went into the trash, while it is there.
    #[not_personal]
    pub deleted_at: Option<Timestamp>,
    /// The folder whose delete took it into the trash with it; none when it was deleted on its own
    /// (or is not in the trash).
    #[not_personal]
    pub deleted_with: Option<FolderId>,
    /// Counts up with every change, for the check that nobody changed it meanwhile (ADR-0019).
    #[not_personal]
    pub version: i64,
}

/// One version of a document (ADR-0051, decision 4): each save of a page and each upload of a file
/// makes one; a draft is none. The newest is what the document holds.
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct DocumentVersion {
    /// The ID of the version: it sorts by the moment it was made.
    #[not_personal]
    pub id: DocumentVersionId,
    /// The document.
    #[not_personal]
    pub document: DocumentId,
    /// The version the document had once this version was saved: the order of the versions of a
    /// document, newest last, also when two were saved in the same moment.
    #[not_personal]
    pub record_version: i64,
    /// Its number among the versions of the document, counted from 1 in the order they were made
    /// and never given twice: *Version 5*, *Restored from version 5*, and the number the event of a
    /// deletion names when a version is deleted (ADR-0051, decision 4). A deleted version leaves a
    /// gap.
    #[not_personal]
    pub number: i64,
    /// Who wrote or uploaded it, with no reference to the person (PRIV-04), shown as *Last changed
    /// by*.
    #[personal(category = "identity", basis = "contract")]
    #[person(author)]
    pub author: UserId,
    /// When it was saved.
    #[not_personal]
    pub saved_at: Timestamp,
    /// The *Change note*, if one was written. Free text by a person.
    #[personal(category = "content", basis = "contract")]
    pub note: Option<String>,
    /// The Markdown of a page; none for a file. Content written by a person.
    #[personal(category = "content", basis = "contract")]
    pub text: Option<String>,
    /// The stored file of a file, by the hash of its content; none for a page.
    #[not_personal]
    pub file: Option<Digest>,
    /// The name the file was uploaded with; none for a page. Free text that could name a person.
    #[personal(category = "content", basis = "contract")]
    pub file_name: Option<String>,
    /// Where the preview of the file of this version is; *Without* for a page.
    #[not_personal]
    pub preview: PreviewStatus,
}

/// The members of the events about a document that a version writes: what *Delete this version*
/// takes a value out of, and nothing else, so a name the document had stays in its history
/// (ADR-0051, decision 4).
pub mod version_members {
    /// The text of a new version of a page.
    pub const TEXT: &str = "text";
    /// The *Change note* of a new version.
    pub const NOTE: &str = "note";
    /// The stored file of a new version of a file, by its hash.
    pub const FILE: &str = "file";
    /// The name a new version of a file was uploaded with.
    pub const FILE_NAME: &str = "file-name";
    /// All of them.
    pub const ALL: [&str; 4] = [TEXT, NOTE, FILE, FILE_NAME];
}

/// What only `deleted` held of its document: its text, the hash of its file, its file name and its
/// change note, each as the changes of the events write it, but none that a version that stays
/// still holds, the document's name, or an empty text. *Delete this version* takes exactly these
/// out of the history of the document (ADR-0051, decision 4), so a value another version or the
/// document itself still has stays in the history.
#[must_use]
pub fn held_only_by(
    deleted: &DocumentVersion,
    staying: &[DocumentVersion],
    name: &str,
) -> Vec<String> {
    let held = |version: &DocumentVersion| -> Vec<String> {
        [
            version.text.clone(),
            version.file.map(|hash| crate::hex::encode(hash.as_bytes())),
            version.file_name.clone(),
            version.note.clone(),
        ]
        .into_iter()
        .flatten()
        .collect()
    };
    let kept: Vec<String> = staying.iter().flat_map(held).collect();
    let mut only = held(deleted);
    only.retain(|value| !value.is_empty() && value != name && !kept.contains(value));
    only.sort();
    only.dedup();
    only
}

/// Where each folder of a project sits, by its ID: the parent of each, none at the top.
pub type FolderTree = HashMap<FolderId, Option<FolderId>>;

/// Whether `target` is `moved` or lies inside it: a move of `moved` into `target` would put the
/// folder inside itself (ADR-0051, decision 1). The walk up from `target` stops at the top, and at a
/// circle that a broken tree would have.
#[must_use]
pub fn is_inside(tree: &FolderTree, moved: FolderId, target: Option<FolderId>) -> bool {
    let mut seen = BTreeSet::new();
    let mut at = target;
    while let Some(folder) = at {
        if folder == moved {
            return true;
        }
        if !seen.insert(folder) {
            return false;
        }
        at = tree.get(&folder).copied().flatten();
    }
    false
}

/// The folders inside `root`, at any depth, `root` not counted: what a delete of `root` takes into
/// the trash with it, besides the documents in all of them.
#[must_use]
pub fn folders_inside(tree: &FolderTree, root: FolderId) -> Vec<FolderId> {
    let mut children: HashMap<FolderId, Vec<FolderId>> = HashMap::new();
    for (folder, parent) in tree {
        if let Some(parent) = parent {
            children.entry(*parent).or_default().push(*folder);
        }
    }
    let mut found = Vec::new();
    let mut seen = BTreeSet::from([root]);
    let mut waiting = vec![root];
    while let Some(folder) = waiting.pop() {
        for child in children.get(&folder).into_iter().flatten() {
            if seen.insert(*child) {
                found.push(*child);
                waiting.push(*child);
            }
        }
    }
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::SequentialIds;

    fn folders(count: usize) -> Vec<FolderId> {
        let mut ids = SequentialIds::default();
        (0..count)
            .map(|_| FolderId::generate(&mut ids).unwrap())
            .collect()
    }

    #[test]
    fn doc_01_an_address_is_random_readable_and_of_one_length() {
        let address = DocumentAddress::from_random([7; 16]);
        assert_eq!(address.as_str().len(), ADDRESS_LENGTH);
        assert_eq!(address.as_str().parse::<DocumentAddress>(), Ok(address));
        assert_eq!("K7Q2XM4".parse::<DocumentAddress>(), Err(InvalidAddress));
        assert_eq!("K7Q2XM4I".parse::<DocumentAddress>(), Err(InvalidAddress));
        assert_eq!("k7q2xm4t".parse::<DocumentAddress>(), Err(InvalidAddress));
        assert!("K7Q2XM4T".parse::<DocumentAddress>().is_ok());
    }

    #[test]
    fn doc_01_a_name_is_a_file_name_and_nothing_is_cut_away() {
        assert_eq!(
            clean_document_name("  Plan.pdf ").as_deref(),
            Some("Plan.pdf")
        );
        assert_eq!(
            clean_document_name("Login flow").as_deref(),
            Some("Login flow")
        );
        assert_eq!(clean_document_name("specs/login"), None);
        assert_eq!(clean_document_name("..\\secret"), None);
        assert_eq!(clean_document_name("a\u{202e}b"), None);
        assert_eq!(clean_document_name("tail."), None);
        assert_eq!(clean_document_name("   "), None);
    }

    #[test]
    fn doc_02_a_change_note_is_optional_and_short() {
        assert_eq!(clean_change_note(None), Ok(None));
        assert_eq!(clean_change_note(Some("  ")), Ok(None));
        assert_eq!(
            clean_change_note(Some(" Fixed\nthe steps ")),
            Ok(Some("Fixed\nthe steps".to_owned()))
        );
        assert_eq!(
            clean_change_note(Some(&"x".repeat(CHANGE_NOTE_MAX))).map(|note| note.is_some()),
            Ok(true)
        );
        assert_eq!(
            clean_change_note(Some(&"x".repeat(CHANGE_NOTE_MAX + 1))),
            Err(InvalidNote)
        );
        assert_eq!(clean_change_note(Some("a\u{7}b")), Err(InvalidNote));
    }

    #[test]
    fn doc_01_a_folder_cannot_move_into_itself_or_below_itself() {
        let [top, middle, low, other] = folders(4).try_into().unwrap();
        let tree = FolderTree::from([
            (top, None),
            (middle, Some(top)),
            (low, Some(middle)),
            (other, None),
        ]);
        assert!(is_inside(&tree, top, Some(top)));
        assert!(is_inside(&tree, top, Some(low)));
        assert!(is_inside(&tree, middle, Some(low)));
        assert!(!is_inside(&tree, low, Some(top)));
        assert!(!is_inside(&tree, top, Some(other)));
        assert!(!is_inside(&tree, top, None));
    }

    #[test]
    fn doc_08_a_delete_takes_every_folder_inside_at_any_depth() {
        let [top, middle, low, other] = folders(4).try_into().unwrap();
        let tree = FolderTree::from([
            (top, None),
            (middle, Some(top)),
            (low, Some(middle)),
            (other, None),
        ]);
        let mut expected = vec![middle, low];
        expected.sort();
        assert_eq!(folders_inside(&tree, top), expected);
        assert_eq!(folders_inside(&tree, low), Vec::<FolderId>::new());
    }

    #[test]
    fn doc_02_a_deleted_version_takes_out_only_what_nothing_else_holds() {
        let mut ids = SequentialIds::default();
        let document = DocumentId::generate(&mut ids).unwrap();
        let mut version = |text: &str, note: Option<&str>| DocumentVersion {
            id: DocumentVersionId::generate(&mut ids).unwrap(),
            document,
            record_version: 1,
            number: 1,
            author: UserId::generate(&mut ids),
            saved_at: Timestamp::UNIX_EPOCH,
            note: note.map(str::to_owned),
            text: Some(text.to_owned()),
            file: None,
            file_name: Some("plan.txt".to_owned()),
            preview: PreviewStatus::Without,
        };
        let deleted = version("Secret.", Some("Restored from version 1"));
        let staying = [
            version("Old.", None),
            version("Secret.", Some("Restored from version 1")),
        ];
        // The text and the note a version that stays holds stay; the name of the document too.
        assert!(held_only_by(&deleted, &staying, "plan.txt").is_empty());
        let lonely = version("Password hunter2.", Some("Oops"));
        assert_eq!(
            held_only_by(&lonely, &staying, "plan.txt"),
            ["Oops".to_owned(), "Password hunter2.".to_owned()]
        );
        // An empty text is in many events and names nothing.
        assert!(held_only_by(&version("", None), &[], "plan.txt").is_empty());
    }

    #[test]
    fn doc_01_only_a_page_and_a_file_are_documents() {
        assert!(!EntryKind::Folder.is_document());
        assert!(EntryKind::Page.is_document());
        assert!(EntryKind::File.is_document());
    }
}
