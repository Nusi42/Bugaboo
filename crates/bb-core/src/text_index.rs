//! The index of the full-text search (ADR-0016, amendments M5 and 2026-12-04): one row for each
//! text of an issue, a folder or a document that a search may look into, with the prepared words of
//! the text (`text_words`). Like the history, it is a read model that an outbox consumer keeps; what
//! a reader may see of it is decided by the search, in the same statement as the permissions, never
//! here.

use jiff::Timestamp;

use crate::id::{DocumentId, EntityId, FolderId, IssueId};
use crate::personal::Entity;
use crate::security_log::Digest;

/// The name of the outbox consumer that keeps the index (ADR-0007): its place in the outbox is
/// kept under this name.
pub const CONSUMER: &str = "text-index";

/// The number of the newest migration that changed what the index holds, so an index made before
/// it has to be made again: migration 25 changed the rule that prepares a text (M5-F53), migration
/// 81 added the names, pages and file texts of documents (DOC-05). A tool that keeps an index of its
/// own (the benchmark's dataset) compares its marker with this. It is also the number the list of
/// migrations gives migration 81 (one definition); when the index changes again, give migration 81
/// its literal 81 back and set this to the new number.
pub const RULE_MIGRATION: i64 = 81;

/// The place the consumer has when the whole index has to be made again from the stored texts (the
/// rule that prepares a text changed, migration 25): the largest place there is, so a read of the
/// events after it finds none and the consumer waits. The first thing a start does about it is to
/// take the head of the outbox, make the rows in pieces, and put the place at that head.
pub const REBUILD_WANTED: i64 = i64::MAX;

words! {
    /// Where a text of an index row comes from. A search leaves out every source the reader may
    /// not see.
    pub enum TextSource {
        /// The title of the issue.
        Title => "title",
        /// The description of the issue.
        Description => "description",
        /// A comment of the issue.
        Comment => "comment",
        /// The name of a file attached to the issue or to one of its comments.
        File => "file",
        /// An own long-text field of the issue.
        Field => "field",
        /// The name of a folder or a document (DOC-05).
        Name => "name",
        /// The Markdown of the newest version of a page, as words.
        Page => "page",
        /// The text inside a stored file, as the child read it: a row of the content, found for
        /// every document whose newest version is that file.
        FileText => "file-text",
    }
}

impl TextSource {
    /// The sources of a folder or a document; every other source is of an issue.
    pub const OF_DOCUMENTS: [Self; 3] = [Self::Name, Self::Page, Self::FileText];
}

/// One text of an issue, a folder, a document or a stored content, as the index keeps it: exactly
/// one of the four is named.
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct IndexedText {
    /// The number of the row.
    #[not_personal]
    pub id: i64,
    /// The issue the text belongs to.
    #[not_personal]
    pub issue: Option<IssueId>,
    /// The folder whose name it is.
    #[not_personal]
    pub folder: Option<FolderId>,
    /// The document the text belongs to.
    #[not_personal]
    pub document: Option<DocumentId>,
    /// The stored content whose text inside it is: once, whatever number of documents point to
    /// it.
    #[not_personal]
    pub content: Option<Digest>,
    /// Where the text comes from.
    #[not_personal]
    pub source: TextSource,
    /// The record the text comes from: the comment, the file or the own field; the issue itself for
    /// its title and description; the folder or the document itself for its name and page; for the
    /// text inside a file, the first half of the hash of its content (a row of a content has no
    /// record of its own).
    #[not_personal]
    #[names_no_person]
    pub source_ref: EntityId,
    /// The prepared words of the text, one space between. It can hold anything a person typed, so it
    /// has the legal basis of the texts it is made from.
    #[personal(category = "content", basis = "contract")]
    pub words: String,
}

/// The text inside a stored file, read once for search by the child process of the previews
/// (DOC-05, ADR-0016, amendment 2026-12-04): kept by the hash of the content, so a file stored once
/// is read once, and gone with its file.
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct FileText {
    /// The SHA-256 of the content.
    #[not_personal]
    pub hash: Digest,
    /// The text, at most `FILE_TEXT_MAX_BYTES`; none when the file gave none (refused, broken, too
    /// slow, or no text inside). It can hold anything a person wrote, so it has the legal basis of
    /// the files it is read from.
    #[personal(category = "content", basis = "contract")]
    pub text: Option<String>,
    /// When it was read.
    #[not_personal]
    pub read_at: Timestamp,
}
