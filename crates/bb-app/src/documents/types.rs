//! What the document use cases take and give back (ARCH-EVENTS: inputs that change something are
//! named after what they do; a read, and the start of an upload, which is a file on its way and no
//! record yet, end in `Query`).

use bb_core::document::{DocumentAddress, EntryKind};
use bb_core::files::PreviewStatus;
use bb_core::given::SetTo;
use bb_core::id::{DocumentVersionId, GroupId, LockToken, UploadId};
use bb_policy::{Masked, PersonRef};
use jiff::Timestamp;
use serde::Serialize;

use crate::projects::ProjectRef;
use crate::relations::IssueLine;

/// Ask for the folders and documents directly in a folder of a project, or at its top.
pub struct DocumentsQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the folder; none for the top.
    pub folder: Option<String>,
    /// Where the page starts.
    pub cursor: Option<String>,
    /// How many to give at most.
    pub limit: u32,
}

/// Ask for the folders and documents in the trash of a project.
pub struct TrashQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// Where the page starts.
    pub cursor: Option<String>,
    /// How many to give at most.
    pub limit: u32,
}

/// Ask for one folder or document of a project.
pub struct DocumentQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the folder or the document.
    pub entry: String,
}

/// Ask for the versions of a document, newest first.
pub struct DocumentVersionsQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the document.
    pub document: String,
    /// Where the page starts: the version before which it starts.
    pub cursor: Option<String>,
    /// How many to give at most.
    pub limit: u32,
}

/// Make a folder or a page in a project.
pub struct CreateDocument {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// A folder or a page; a file comes by an upload.
    pub kind: EntryKind,
    /// What it is called.
    pub name: String,
    /// The address of the folder it goes into; none for the top.
    pub folder: Option<String>,
    /// The Markdown of a new page; none for an empty page. A folder takes none.
    pub text: Option<String>,
    /// The *Change note* of the first version of a page.
    pub note: Option<String>,
    /// The ready-made page a new page starts from, by its ID: its text is copied (DOC-06). A page
    /// that also gives a text takes its own.
    pub ready_made: Option<bb_core::id::ReadyMadePageId>,
}

/// Rename a folder or a document, or move it to another folder of its project: what is `Some` is
/// changed.
pub struct ChangeDocument {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the folder or the document.
    pub entry: String,
    /// The version the person looked at.
    pub version: i64,
    /// A new name.
    pub name: Option<String>,
    /// The folder it moves into, by its address; `SetTo::Nothing` moves it to the top.
    pub folder: Option<SetTo<String>>,
    /// The values of own fields of a page or a file, by the key of the field (`null` takes one
    /// away): set under the version check of the document, not versioned with a page (CF-08).
    pub fields: std::collections::BTreeMap<String, serde_json::Value>,
}

/// Put a folder (with what it holds) or a document into the trash, or take it out again (*Undo*).
pub struct DeleteDocument {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the folder or the document.
    pub entry: String,
}

/// Restrict a folder or a document to chosen groups, change its groups, or take the restriction
/// away (no groups).
pub struct RestrictDocument {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the folder or the document.
    pub entry: String,
    /// The version the person looked at.
    pub version: i64,
    /// The groups whose people may see it; none takes the restriction away.
    pub groups: Vec<GroupId>,
    /// Whether a restricted folder is also kept from AI (AI-03).
    pub kept_from_ai: bool,
}

/// Save the text of a page under its edit lock: a new version.
pub struct SavePage {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the page.
    pub document: String,
    /// The Markdown.
    pub text: String,
    /// The version of the page the person started from.
    pub version: i64,
    /// The token the edit lock was taken with.
    pub lock_token: LockToken,
    /// The *Change note* of the version.
    pub note: Option<String>,
}

/// Start an upload of a new file into a folder of a project, or of a new version of a file.
pub struct StartDocumentUploadQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the folder a new file goes into; none for the top.
    pub folder: Option<String>,
    /// The address of the file a new version is for; none for a new file.
    pub document: Option<String>,
    /// The name of the file.
    pub name: String,
    /// Its size in bytes.
    pub size: u64,
}

/// Finish an upload of the documents: a new file, or a new version of one.
pub struct FinishDocumentUpload {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The upload.
    pub upload: UploadId,
    /// The *Change note* of the version.
    pub note: Option<String>,
    /// For the holder of the file's lock: keep the lock after this new version (*Keep it locked*);
    /// otherwise the new version ends it.
    pub keep_locked: bool,
}

/// Ask for two versions of a document side by side (*Compare*).
pub struct CompareVersionsQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the document.
    pub document: String,
    /// The number of one version.
    pub from: i64,
    /// The number of the other.
    pub to: i64,
}

/// Make a new version of a document from an old one (*Restore*).
pub struct RestoreVersion {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the document.
    pub document: String,
    /// The number of the old version.
    pub number: i64,
    /// The version of the document the person looked at.
    pub version: i64,
    /// For a page: the token its edit lock was taken with, as for a save.
    pub lock_token: Option<LockToken>,
    /// For the holder of a file's lock: keep the lock after the new version (*Keep it locked*);
    /// otherwise the new version ends it, as an upload does.
    pub keep_locked: bool,
}

/// Delete one older version of a document for good (*Delete this version*).
pub struct DeleteVersion {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the document.
    pub document: String,
    /// The number of the version.
    pub number: i64,
}

/// Take, end or ask about the lock for editing of a file.
pub struct FileLockChange {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The project, by its ID or short name.
    pub project: String,
    /// The address of the file.
    pub document: String,
    /// The version of the file the person looked at; taking a lock needs it.
    pub version: Option<i64>,
}

/// One folder or document in the list of a folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EntryView {
    /// Its address.
    pub id: DocumentAddress,
    /// A folder, a page or a file.
    pub kind: EntryKind,
    /// What it is called.
    pub name: String,
    /// When it was changed last.
    pub changed_at: Timestamp,
    /// Counts up with every change.
    pub version: i64,
    /// Whether it or a folder above it is restricted.
    pub restricted: bool,
    /// The lock for editing of a file, while one holds.
    pub lock: Option<FileLockView>,
}

impl Masked for EntryView {}

/// A page of what a folder holds: the folders first, then the documents, each by name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DocumentsPage {
    /// The folders and documents.
    pub items: Vec<EntryView>,
    /// The cursor of the next page, if there is one.
    pub next_cursor: Option<String>,
}

impl Masked for DocumentsPage {}

/// One folder or document in the trash of a project: one that was deleted on its own, not with a
/// folder above it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TrashedView {
    /// Its address.
    pub id: DocumentAddress,
    /// A folder, a page or a file.
    pub kind: EntryKind,
    /// What it is called.
    pub name: String,
    /// When it went into the trash.
    pub deleted_at: Timestamp,
    /// Who put it there, shown as *Last changed by* is.
    pub deleted_by: PersonRef,
    /// The folders it was in, the top first, as far as the reader sees them.
    pub from: Vec<FolderStep>,
    /// For a folder, how many pages and files went into the trash with it, as far as the reader sees them.
    pub inside: Option<TrashedInside>,
}

/// What went into the trash with a folder, counted over what the reader sees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct TrashedInside {
    /// The pages.
    pub pages: u64,
    /// The files.
    pub files: u64,
}

/// A page of the trash of a project, the newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TrashPage {
    /// The folders and documents.
    pub items: Vec<TrashedView>,
    /// The cursor of the next page, if there is one.
    pub next_cursor: Option<String>,
    /// How many days the trash holds what was deleted before it leaves the list.
    pub trash_days: i64,
    /// The years the project keeps its documents inside the trash and after, only when that is
    /// longer than the trash lists them: the project's own period where it is longer than the
    /// organization's.
    pub kept_years: Option<i64>,
}

impl Masked for TrashPage {}

/// A page or a file as a line of a list outside its folder: an issue's *Documents*, a
/// notification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DocumentLine {
    /// The project of the document.
    pub project: ProjectRef,
    /// Its address.
    pub id: DocumentAddress,
    /// A page or a file.
    pub kind: EntryKind,
    /// What it is called.
    pub name: String,
}

/// The text of a page as a person reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PageView {
    /// The Markdown.
    pub text: String,
    /// The text as safe HTML, rendered by `bb-markdown` with the organization's image hosts: an
    /// issue ID is a chip only where the reader sees the issue.
    pub html: String,
    /// The issues of the chips, as the reader sees them: their status and title. An issue the
    /// reader does not see is not here and stays text in the HTML.
    pub issues: Vec<IssueLine>,
}

/// The file of a file document, its newest version, as a person gets it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FileView {
    /// The name the file was uploaded with.
    pub name: String,
    /// The real type, read from the content.
    pub media_type: String,
    /// The size in bytes.
    pub size: u64,
    /// Whether it is plain text: a file of no type its content tells, whose words the server has
    /// read as UTF-8 (the text kept for search). A text file has its words compared like a page.
    pub plain_text: bool,
    /// The signed link that downloads it, good for five minutes and for this person.
    pub download_link: String,
    /// Where its preview is.
    pub preview: PreviewStatus,
    /// The signed link of the preview, while there is one.
    pub preview_link: Option<String>,
    /// Where the virus check of its content stands.
    pub check: bb_core::file_check::CheckState,
}

/// A folder or a document as a person who may see the project's documents sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DocumentView {
    /// Its address: only this counts in `/p/<project>/docs/<id>/<name>`.
    pub id: DocumentAddress,
    /// The record its events, its edit lock and its drafts name.
    pub record: bb_core::event::EntityRef,
    /// A folder, a page or a file.
    pub kind: EntryKind,
    /// What it is called.
    pub name: String,
    /// The project.
    pub project: ProjectRef,
    /// The address of the folder it sits in; none at the top.
    pub folder: Option<DocumentAddress>,
    /// Who changed it last (*Last changed by*): for a document the author of its newest version.
    pub changed_by: PersonRef,
    /// When it was changed last.
    pub changed_at: Timestamp,
    /// The *Change note* of the newest version of a document.
    pub note: Option<String>,
    /// The text of a page.
    pub page: Option<PageView>,
    /// The file of a file.
    pub file: Option<FileView>,
    /// Whether it is in the trash.
    pub in_trash: bool,
    /// What the person may do with it.
    pub may: DocumentRights,
    /// Whether a new version may be uploaded, or an older one restored: it may be changed and no
    /// lock of somebody else holds it. The one answer of the screen for both, as the server
    /// judges them.
    pub may_new_version: bool,
    /// The lock for editing of a file, while one holds.
    pub lock: Option<FileLockView>,
    /// What the person is told of its restrictions.
    pub restriction: RestrictionsView,
    /// Whether the person follows the document (ISS-07); none for a folder, which nobody follows.
    pub following: Option<bool>,
    /// The values of own fields of a page or a file that the person may see (CF-08).
    pub own_fields: bb_core::own_fields_value::OwnValues,
    /// How a page made with AI was written (*Written with the assistant*, COMP-09); none for a
    /// page a person made, a file and a folder.
    pub written_by: Option<crate::runs::WrittenByView>,
    /// Counts up with every change.
    pub version: i64,
}

impl Masked for DocumentView {}

/// A group of a restriction, as a person who sees the restricted folder or document sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RestrictionGroupView {
    /// The ID of the group.
    pub id: GroupId,
    /// Its name.
    pub name: String,
}

/// What a person who sees a folder or a document is told of its restrictions (ADR-0051, decision
/// 6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RestrictionsView {
    /// Its own restriction, when it is restricted.
    pub own: Option<RestrictionView>,
    /// Whether a folder above it is restricted, which holds for it too.
    pub above: bool,
    /// Whether it or a folder above it is restricted: the one fact the tree marks, as the server says it.
    pub restricted: bool,
    /// The groups it may be restricted to, where a folder above is restricted: only those that
    /// every restricted folder above has. Only for a person who may restrict it.
    pub allowed: Option<Vec<RestrictionGroupView>>,
    /// Whether the person may restrict it (*Decide who has which role*).
    pub may_restrict: bool,
}

/// The restriction of a folder or a document (ADR-0051, decision 6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RestrictionView {
    /// Its groups, by name: only for a person who may restrict it; the others are told only that
    /// it is restricted.
    pub groups: Option<Vec<RestrictionGroupView>>,
    /// Whether a folder is also kept from AI.
    pub kept_from_ai: bool,
}

/// What a person may do with a folder or a document, by the permissions of documents they hold in
/// its project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct DocumentRights {
    /// Rename, move and change it (*Change documents*).
    pub change: bool,
    /// Delete it into the trash and restore it (*Delete documents*).
    pub delete: bool,
    /// Delete an older version of it for good (*Manage versions*).
    pub manage_versions: bool,
}

/// The lock for editing of a file, as a person who sees the file sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FileLockView {
    /// Who holds it.
    pub holder: PersonRef,
    /// Since when.
    pub since: Timestamp,
    /// When it ends by itself.
    pub ends_at: Timestamp,
    /// Whether the person who reads it holds it.
    pub mine: bool,
    /// Whether the person may *Unlock* it: its holder, or with *Delete documents* somebody else.
    pub may_unlock: bool,
}

/// One version of a document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VersionView {
    /// The ID of the version.
    pub id: DocumentVersionId,
    /// Its number among the versions of the document (*Version 5*).
    pub number: i64,
    /// Who saved or uploaded it, shown as *Last changed by* is.
    pub author: PersonRef,
    /// When.
    pub saved_at: Timestamp,
    /// Its *Change note*.
    pub note: Option<String>,
    /// The name the file of a file was uploaded with; none for a page.
    pub file_name: Option<String>,
    /// How the first version of a page made with AI was written (COMP-09); none for every other
    /// version.
    pub written_by: Option<crate::runs::WrittenByView>,
}

/// A page of the versions of a document, newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VersionPage {
    /// The versions.
    pub items: Vec<VersionView>,
    /// The cursor of the next page, if there is one.
    pub next_cursor: Option<String>,
}

impl Masked for VersionPage {}

/// Ask for the folders and documents that hold some words (DOC-05): in one project, or in every
/// project whose documents the person sees.
pub struct DocumentSearchQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The words, as typed; a word may end in `*`.
    pub words: String,
    /// The project, by its ID or short name; none for every project.
    pub project: Option<String>,
    /// Only the names: Quick search.
    pub only_names: bool,
    /// Where the page starts.
    pub cursor: Option<String>,
    /// How many to give at most.
    pub limit: u32,
}

/// A folder above a hit, as the reader may see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FolderStep {
    /// Its address.
    pub id: DocumentAddress,
    /// What it is called.
    pub name: String,
}

impl Masked for FolderStep {}

/// One hit of *Search documents*: the folder or document, where it sits, where the words were
/// found and a short piece of text around the first word.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DocumentHitView {
    /// Its address.
    pub id: DocumentAddress,
    /// What it is.
    pub kind: EntryKind,
    /// What it is called.
    pub name: String,
    /// Its project.
    pub project: ProjectRef,
    /// The folders above it, the top first; empty at the top.
    pub path: Vec<FolderStep>,
    /// Where the first word was found.
    pub found_in: bb_core::document_search::FoundIn,
    /// The words around it, as the index keeps them.
    pub piece: String,
    /// When it changed last.
    pub changed_at: Timestamp,
}

impl Masked for DocumentHitView {}

/// A page of hits, in the order of the search, with no total.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DocumentHitPage {
    /// The hits.
    pub items: Vec<DocumentHitView>,
    /// Where the next page starts; none at the end.
    pub next_cursor: Option<String>,
}

impl Masked for DocumentHitPage {}

/// One version as *Compare* shows it: its facts, and the text of a page or the file of a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VersionContent {
    /// Its number, author, time and change note.
    pub version: VersionView,
    /// The Markdown of a page, whose words the screen compares by the one comparison of *Show
    /// changes*.
    pub text: Option<String>,
    /// The file of a file, with the signed links of the file and its preview: a text file is
    /// compared by its words as a page is.
    pub file: Option<FileView>,
}

/// Two versions of a document side by side (*Compare*).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VersionComparison {
    /// The one asked for first.
    pub from: VersionContent,
    /// The other.
    pub to: VersionContent,
}

impl Masked for VersionComparison {}
