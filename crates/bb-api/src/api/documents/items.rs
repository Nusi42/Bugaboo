//! The items and bodies of the routes of documents: what the answers hold and what a request
//! sends, with the tables of the fields of the lists.

use std::collections::BTreeMap;

use bb_app::documents::{
    DocumentView, EntryView, FileLockView, FileView, PageView, RestrictionsView, TrashedView,
    VersionComparison, VersionContent, VersionView,
};
use bb_core::document::EntryKind;
use bb_core::file_check::CheckState;
use bb_core::files::PreviewStatus;
use bb_core::given::SetTo;
use bb_core::own_fields_value::OwnValues;
use bb_policy::{Masked, PersonRef};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::super::VERSION_PATH;
use super::super::access_bodies::NamedRef;
use super::super::projects::ProjectRef;
use super::super::relations::IssueRef;
use crate::lean::FieldSpec;

/// The name of the list of a folder, so its cursors are its own.
pub(super) const DOCUMENTS_LIST: &str = "documents";

/// The name of the list of the versions of a document, so its cursors are their own.
pub(super) const VERSIONS_LIST: &str = "document-versions";

/// The fields of an entry of a folder: all of them by default, an entry is small.
pub(super) const ENTRY_FIELDS: [FieldSpec; 7] = [
    FieldSpec::by_default("id"),
    FieldSpec::by_default("kind"),
    FieldSpec::by_default("name"),
    FieldSpec::by_default("changed_at"),
    FieldSpec::by_default("version"),
    FieldSpec::by_default("restricted"),
    FieldSpec::by_default("lock"),
];

/// The name of the list of the trash of a project, so its cursors are its own.
pub(super) const TRASH_LIST: &str = "documents-trash";

/// The fields of an entry of the trash: all of them by default, an entry is small.
pub(super) const TRASHED_FIELDS: [FieldSpec; 8] = [
    FieldSpec::by_default("id"),
    FieldSpec::by_default("kind"),
    FieldSpec::by_default("name"),
    FieldSpec::by_default("deleted_at"),
    FieldSpec::by_default("deleted_by"),
    FieldSpec::by_default("from"),
    FieldSpec::by_default("pages_inside"),
    FieldSpec::by_default("files_inside"),
];

/// The fields of a version: all of them by default.
pub(super) const VERSION_FIELDS: [FieldSpec; 7] = [
    FieldSpec::by_default("id"),
    FieldSpec::by_default("number"),
    FieldSpec::by_default("author"),
    FieldSpec::by_default("saved_at"),
    FieldSpec::by_default("note"),
    FieldSpec::by_default("file_name"),
    FieldSpec::by_default("written_by"),
];

/// The address of a signed link of a file of the documents.
fn url_of(link: &str) -> String {
    format!("{VERSION_PATH}/document-files/{link}")
}

/// A folder or a document in the list of a folder.
#[derive(Serialize, ToSchema)]
pub(crate) struct DocumentEntryItem {
    /// Its address: only this counts in `/p/<project>/docs/<id>/<name>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    /// A folder, a page or a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<EntryKind>,
    /// What it is called.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// When it was changed last.
    #[serde(skip_serializing_if = "Option::is_none")]
    changed_at: Option<String>,
    /// Counts up with every change.
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<i64>,
    /// Whether it or a folder above it is restricted: the tree marks it quietly. Never says to whom.
    #[serde(skip_serializing_if = "Option::is_none")]
    restricted: Option<bool>,
    /// The lock for editing of a file, while one holds: the tree shows its badge.
    #[serde(skip_serializing_if = "Option::is_none")]
    lock: Option<EntryLockRef>,
}

impl Masked for DocumentEntryItem {}

impl From<&EntryView> for DocumentEntryItem {
    fn from(entry: &EntryView) -> Self {
        Self {
            id: Some(entry.id.to_string()),
            kind: Some(entry.kind),
            name: Some(entry.name.clone()),
            changed_at: Some(entry.changed_at.to_string()),
            version: Some(entry.version),
            restricted: Some(entry.restricted),
            lock: entry.lock.as_ref().map(EntryLockRef::from),
        }
    }
}

/// A folder or a document in the trash of a project: one that was deleted on its own.
#[derive(Serialize, ToSchema)]
pub(crate) struct DocumentTrashedItem {
    /// Its address: only this counts in `/p/<project>/docs/<id>/<name>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    /// A folder, a page or a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<EntryKind>,
    /// What it is called.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// When it went into the trash.
    #[serde(skip_serializing_if = "Option::is_none")]
    deleted_at: Option<String>,
    /// Who put it there, as the reader may see people of the kind *Last changed by*.
    #[serde(skip_serializing_if = "Option::is_none")]
    deleted_by: Option<PersonRef>,
    /// The folders it was in, the top first, as far as the reader sees them.
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<Vec<NamedRef>>,
    /// For a folder, how many pages went into the trash with it, as far as the reader sees them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pages_inside: Option<u64>,
    /// For a folder, how many files went into the trash with it, as far as the reader sees them.
    #[serde(skip_serializing_if = "Option::is_none")]
    files_inside: Option<u64>,
}

impl Masked for DocumentTrashedItem {}

impl From<&TrashedView> for DocumentTrashedItem {
    fn from(entry: &TrashedView) -> Self {
        Self {
            id: Some(entry.id.to_string()),
            kind: Some(entry.kind),
            name: Some(entry.name.clone()),
            deleted_at: Some(entry.deleted_at.to_string()),
            deleted_by: Some(entry.deleted_by.clone()),
            from: Some(entry.from.iter().map(NamedRef::from).collect()),
            pages_inside: entry.inside.map(|inside| inside.pages),
            files_inside: entry.inside.map(|inside| inside.files),
        }
    }
}

/// The text of a page.
#[derive(Serialize, ToSchema)]
pub(crate) struct DocumentPageBody {
    /// The Markdown.
    text: String,
    /// The text as safe HTML, made by the server with the renderer of the editor's preview (the
    /// mark `x-safe-html`): an issue ID is a chip only where the reader sees the issue.
    html: String,
    /// The issues of the chips of the page, each the reader sees, with its status and title; an
    /// issue the reader does not see is not here and stays text.
    issues: Vec<IssueRef>,
}

impl From<&PageView> for DocumentPageBody {
    fn from(page: &PageView) -> Self {
        Self {
            text: page.text.clone(),
            html: page.html.clone(),
            issues: page.issues.iter().map(IssueRef::from).collect(),
        }
    }
}

/// The file of a file document: its newest version.
#[derive(Serialize, ToSchema)]
pub(crate) struct DocumentFileBody {
    /// The name the file was uploaded with.
    name: String,
    /// The real type, read from its content.
    media_type: String,
    /// The size in bytes.
    size: u64,
    /// Whether it is plain text: a file of no type its content tells, whose words the server has
    /// read. A text file has its words compared like a page.
    plain_text: bool,
    /// The signed link that downloads the file: good for five minutes and for this reader only,
    /// and judged again when it is used.
    download_url: String,
    /// Where the preview is: on its way (`pending`), `ready` or `without`.
    preview: PreviewStatus,
    /// The signed link of the preview, once it is `ready`.
    #[serde(skip_serializing_if = "Option::is_none")]
    preview_url: Option<String>,
    /// Where the virus check of the file stands: a file that waits for it or is held back cannot
    /// be downloaded, and its download link answers so.
    check: CheckState,
    /// Whether the file may be downloaded and previewed: the virus check found it clean, or it was
    /// stored while the check was off.
    given: bool,
}

impl From<&FileView> for DocumentFileBody {
    fn from(file: &FileView) -> Self {
        Self {
            name: file.name.clone(),
            media_type: file.media_type.clone(),
            size: file.size,
            plain_text: file.plain_text,
            download_url: url_of(&file.download_link),
            preview: file.preview,
            preview_url: file.preview_link.as_deref().map(url_of),
            check: file.check,
            given: file.check.is_given(),
        }
    }
}

/// A folder or a document, as a person who may see the documents of its project sees it.
#[derive(Serialize, ToSchema)]
pub(crate) struct DocumentItem {
    /// Its address: only this counts in `/p/<project>/docs/<id>/<name>`, so a rename or a move
    /// keeps every link.
    id: String,
    /// The ID of the folder or document as its edit lock and drafts name it, with the kind of
    /// record `document_folder` or `document`.
    record_id: String,
    /// A folder, a page or a file.
    kind: EntryKind,
    /// What it is called, unique among what its folder holds.
    name: String,
    /// The project.
    project: ProjectRef,
    /// The address of the folder it sits in; left out at the top.
    #[serde(skip_serializing_if = "Option::is_none")]
    folder: Option<String>,
    /// Who changed it last, as the reader may see people of the kind *Last changed by*.
    changed_by: PersonRef,
    /// When it was changed last.
    changed_at: String,
    /// The *Change note* of the newest version of a document, if it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    /// The text of a page.
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<DocumentPageBody>,
    /// The file of a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<DocumentFileBody>,
    /// Whether it is in the trash.
    in_trash: bool,
    /// Whether the reader may rename, move and change it (*Change documents*).
    may_change: bool,
    /// Whether the reader may delete it into the trash and restore it (*Delete documents*).
    may_delete: bool,
    /// What the reader is told of its restrictions.
    restriction: DocumentRestrictionBody,
    /// Whether the reader follows the document; left out for a folder, which nobody follows.
    #[serde(skip_serializing_if = "Option::is_none")]
    following: Option<bool>,
    /// The values of the own fields of a page or a file, by the key (ID) of the field: only the
    /// fields the reader may see.
    own_fields: OwnValues,
    /// What the reader may do with its versions.
    versions: VersionRightsItem,
    /// The lock for editing of a file, while one holds; left out otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    lock: Option<FileLockItem>,
    /// How a page made with AI was written (*Written with the assistant*); left out for a page a
    /// person made, a file and a folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    written_by: Option<crate::api::comments::WrittenByRef>,
    /// Counts up with every change. A change is made on the version that was looked at.
    version: i64,
}

/// The restrictions of a folder or a document as the reader is told them: only the people in one of
/// the groups of every restriction, among those who see the project's documents, see it and what
/// is inside.
#[derive(Serialize, ToSchema)]
pub(crate) struct DocumentRestrictionBody {
    /// Its own restriction; left out when it is not restricted itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    own: Option<OwnRestrictionBody>,
    /// Whether a folder above it is restricted, which holds for it too.
    restricted_above: bool,
    /// Whether it or a folder above it is restricted: what the tree marks, said by the server.
    restricted: bool,
    /// The groups it may be restricted to where a folder above is restricted: only those every restricted folder above
    /// has. Left out when nothing above is restricted and for a reader who may not restrict it.
    #[serde(skip_serializing_if = "Option::is_none")]
    allowed_groups: Option<Vec<NamedRef>>,
    /// Whether the reader may restrict it (*Decide who has which role*).
    may_restrict: bool,
}

/// The restriction of a folder or a document itself.
#[derive(Serialize, ToSchema)]
pub(crate) struct OwnRestrictionBody {
    /// Its groups, by name: only for a reader who may restrict it; left out for the others, who
    /// are told only that it is restricted.
    #[serde(skip_serializing_if = "Option::is_none")]
    groups: Option<Vec<NamedRef>>,
    /// Whether a restricted folder is also kept from AI.
    kept_from_ai: bool,
}

impl From<&RestrictionsView> for DocumentRestrictionBody {
    fn from(view: &RestrictionsView) -> Self {
        Self {
            own: view.own.as_ref().map(|own| OwnRestrictionBody {
                groups: own.groups.as_ref().map(|groups| {
                    groups
                        .iter()
                        .map(|group| NamedRef {
                            id: group.id.to_string(),
                            name: group.name.clone(),
                        })
                        .collect()
                }),
                kept_from_ai: own.kept_from_ai,
            }),
            restricted_above: view.above,
            restricted: view.restricted,
            allowed_groups: view.allowed.as_ref().map(|groups| {
                groups
                    .iter()
                    .map(|group| NamedRef {
                        id: group.id.to_string(),
                        name: group.name.clone(),
                    })
                    .collect()
            }),
            may_restrict: view.may_restrict,
        }
    }
}

/// What the reader may do with the versions of a document.
#[derive(Serialize, ToSchema)]
pub(crate) struct VersionRightsItem {
    /// Whether the reader may delete an older version for good (*Delete this version*, with
    /// *Manage versions*).
    may_delete: bool,
    /// Whether the reader may upload a new version of it or restore an older one: they may change it
    /// and no lock of somebody else holds it.
    may_new_version: bool,
}

/// The lock for editing of a file (*Lock for editing*).
#[derive(Serialize, ToSchema)]
pub(crate) struct FileLockItem {
    /// Who holds it, as the reader may see people of the kind *Last changed by*.
    holder: PersonRef,
    /// Since when.
    since: String,
    /// When it ends by itself.
    ends_at: String,
    /// Whether the reader holds it.
    mine: bool,
    /// Whether the reader may *Unlock* it: its holder, or with *Delete documents* somebody else.
    may_unlock: bool,
}

impl From<&FileLockView> for FileLockItem {
    fn from(lock: &FileLockView) -> Self {
        Self {
            holder: lock.holder.clone(),
            since: lock.since.to_string(),
            ends_at: lock.ends_at.to_string(),
            mine: lock.mine,
            may_unlock: lock.may_unlock,
        }
    }
}

/// The lock for editing of a file as the list of a folder names it: who holds it and since when, and what the
/// reader may do, for the badge of the tree.
#[derive(Serialize, ToSchema)]
pub(crate) struct EntryLockRef {
    /// Who holds it, as the reader may see people of the kind *Last changed by*.
    holder: PersonRef,
    /// Since when.
    since: String,
    /// Whether the reader holds it.
    mine: bool,
    /// Whether the reader may *Unlock* it.
    may_unlock: bool,
}

impl From<&FileLockView> for EntryLockRef {
    fn from(lock: &FileLockView) -> Self {
        Self {
            holder: lock.holder.clone(),
            since: lock.since.to_string(),
            mine: lock.mine,
            may_unlock: lock.may_unlock,
        }
    }
}

/// The groups a folder or a document is restricted to; none takes the restriction away.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RestrictBody {
    /// The version the person looked at.
    pub(super) version: i64,
    /// The IDs of the groups whose people may see it.
    pub(super) groups: Vec<String>,
    /// Whether a restricted folder is also kept from AI; never for a document.
    #[serde(default)]
    pub(super) kept_from_ai: bool,
}

impl Masked for DocumentItem {
    fn mask(value: &mut bb_policy::MaskedValue, mask: &bb_policy::FieldMask) {
        bb_policy::drop_hidden_own_fields(value, "own_fields", mask);
    }
}

impl From<&DocumentView> for DocumentItem {
    fn from(view: &DocumentView) -> Self {
        Self {
            id: view.id.to_string(),
            record_id: view.record.id.to_string(),
            kind: view.kind,
            name: view.name.clone(),
            project: ProjectRef::from(&view.project),
            folder: view.folder.as_ref().map(ToString::to_string),
            changed_by: view.changed_by.clone(),
            changed_at: view.changed_at.to_string(),
            note: view.note.clone(),
            page: view.page.as_ref().map(DocumentPageBody::from),
            file: view.file.as_ref().map(DocumentFileBody::from),
            in_trash: view.in_trash,
            may_change: view.may.change,
            may_delete: view.may.delete,
            restriction: DocumentRestrictionBody::from(&view.restriction),
            following: view.following,
            own_fields: view.own_fields.clone(),
            versions: VersionRightsItem {
                may_delete: view.may.manage_versions,
                may_new_version: view.may_new_version,
            },
            lock: view.lock.as_ref().map(FileLockItem::from),
            written_by: view
                .written_by
                .as_ref()
                .map(crate::api::comments::WrittenByRef::from),
            version: view.version,
        }
    }
}

/// One version of a document.
#[derive(Serialize, ToSchema)]
pub(crate) struct DocumentVersionItem {
    /// The ID of the version.
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    /// Its number among the versions of the document (*Version 5*): never given twice.
    #[serde(skip_serializing_if = "Option::is_none")]
    number: Option<i64>,
    /// Who saved or uploaded it, as the reader may see people of the kind *Last changed by*.
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<PersonRef>,
    /// When.
    #[serde(skip_serializing_if = "Option::is_none")]
    saved_at: Option<String>,
    /// Its *Change note*; left out when it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    /// The name the file of a file was uploaded with; left out for a page.
    #[serde(skip_serializing_if = "Option::is_none")]
    file_name: Option<String>,
    /// How the first version of a page made with AI was written; left out for every other version.
    #[serde(skip_serializing_if = "Option::is_none")]
    written_by: Option<crate::api::comments::WrittenByRef>,
}

impl Masked for DocumentVersionItem {}

impl From<&VersionView> for DocumentVersionItem {
    fn from(version: &VersionView) -> Self {
        Self {
            id: Some(version.id.to_string()),
            number: Some(version.number),
            author: Some(version.author.clone()),
            saved_at: Some(version.saved_at.to_string()),
            note: version.note.clone(),
            file_name: version.file_name.clone(),
            written_by: version
                .written_by
                .as_ref()
                .map(crate::api::comments::WrittenByRef::from),
        }
    }
}

/// One version as *Compare* shows it.
#[derive(Serialize, ToSchema)]
pub(crate) struct VersionContentItem {
    /// Its number, author, time and change note.
    version: DocumentVersionItem,
    /// The Markdown of a version of a page: the screen compares its words as *Show changes* does.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    /// The file of a version of a file, with the signed links of the file and its preview.
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<DocumentFileBody>,
}

impl From<&VersionContent> for VersionContentItem {
    fn from(content: &VersionContent) -> Self {
        Self {
            version: DocumentVersionItem::from(&content.version),
            text: content.text.clone(),
            file: content.file.as_ref().map(DocumentFileBody::from),
        }
    }
}

/// Two versions of a document side by side (*Compare*).
#[derive(Serialize, ToSchema)]
pub(crate) struct VersionComparisonItem {
    /// The version asked for as `from`.
    from: VersionContentItem,
    /// The version asked for as `to`.
    to: VersionContentItem,
}

impl Masked for VersionComparisonItem {}

impl From<&VersionComparison> for VersionComparisonItem {
    fn from(comparison: &VersionComparison) -> Self {
        Self {
            from: VersionContentItem::from(&comparison.from),
            to: VersionContentItem::from(&comparison.to),
        }
    }
}

/// The two versions to compare, by their numbers.
#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct CompareParams {
    /// The number of one version.
    pub(super) from: i64,
    /// The number of the other.
    pub(super) to: i64,
}

/// A version to restore: a new version is made from it.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RestoreVersionBody {
    /// The version of the document the person looked at.
    pub(super) version: i64,
    /// For a page: the token its edit lock was taken with, as for a save.
    pub(super) lock_token: Option<String>,
    /// For the holder of a file's lock: keep the lock after the new version (*Keep it locked*);
    /// left out or `false` ends it, as an upload does.
    #[serde(default)]
    pub(super) keep_locked: bool,
}

/// A file to lock for editing.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct LockFileBody {
    /// The version of the file the person looked at.
    pub(super) version: i64,
}

/// The folder whose content is listed.
#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct FolderParams {
    /// The address of the folder; left out for the top of the project's documents.
    pub(super) folder: Option<String>,
}

/// A folder or a page to make.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewDocumentBody {
    /// `folder` or `page`; a file comes by an upload.
    pub(super) kind: EntryKind,
    /// What it is called, unique among what its folder holds: a file name, with no `/` or `\`.
    pub(super) name: String,
    /// The address of the folder it goes into; left out for the top.
    pub(super) folder: Option<String>,
    /// The Markdown a new page starts with; left out for an empty page. Not for a folder.
    pub(super) text: Option<String>,
    /// The *Change note* of the first version of a page, at most 500 characters.
    pub(super) note: Option<String>,
    /// The ID of the ready-made page a new page starts from: its text is copied, and changing the
    /// ready-made page later changes no page. Only for a page without a `text`.
    pub(super) ready_made: Option<String>,
}

/// What to change about a folder or a document: what is left out stays as it is.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChangeDocumentBody {
    /// The version the person looked at.
    pub(super) version: i64,
    /// A new name.
    pub(super) name: Option<String>,
    /// The address of the folder it moves into; `null` moves it to the top.
    #[serde(default, deserialize_with = "bb_core::given::deserialize")]
    #[schema(value_type = Option<String>, nullable)]
    pub(super) folder: Option<SetTo<String>>,
    /// The values of own fields of a page or a file to set, by the key (ID) of the field; `null`
    /// takes a value away. They are not versioned with a page.
    #[serde(default)]
    #[schema(value_type = OwnValues)]
    pub(super) fields: BTreeMap<String, serde_json::Value>,
}

/// The text of a page to save under its edit lock.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavePageBody {
    /// The version of the page the person started from.
    pub(super) version: i64,
    /// The token the edit lock was taken with.
    pub(super) lock_token: String,
    /// The new text, in Markdown.
    pub(super) text: String,
    /// The *Change note* of the version, at most 500 characters.
    pub(super) note: Option<String>,
}

/// A file to upload into the documents.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct StartDocumentUploadBody {
    /// The name of the file as the device has it. A path is cut off.
    pub(super) name: String,
    /// The size in bytes.
    pub(super) size: u64,
    /// The address of the folder a new file goes into; left out for the top.
    pub(super) folder: Option<String>,
    /// The address of the file a new version is for; left out for a new file.
    pub(super) document: Option<String>,
}

/// The end of an upload of the documents.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct FinishDocumentUploadBody {
    /// The *Change note* of the version, at most 500 characters.
    pub(super) note: Option<String>,
    /// For the holder of the file's lock: keep the lock after this new version (*Keep it locked*);
    /// left out or `false` ends it.
    #[serde(default)]
    pub(super) keep_locked: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_01_the_field_tables_name_exactly_the_fields_of_their_items() {
        let entry = DocumentEntryItem {
            id: Some(String::new()),
            kind: Some(EntryKind::Page),
            name: Some(String::new()),
            changed_at: Some(String::new()),
            version: Some(1),
            restricted: Some(false),
            lock: Some(EntryLockRef {
                holder: PersonRef::Someone,
                since: String::new(),
                mine: false,
                may_unlock: false,
            }),
        };
        crate::lean::assert_fields_are_the_keys_of(&ENTRY_FIELDS, &entry);
        let trashed = DocumentTrashedItem {
            id: Some(String::new()),
            kind: Some(EntryKind::Page),
            name: Some(String::new()),
            deleted_at: Some(String::new()),
            deleted_by: Some(PersonRef::Someone),
            from: Some(Vec::new()),
            pages_inside: Some(0),
            files_inside: Some(0),
        };
        crate::lean::assert_fields_are_the_keys_of(&TRASHED_FIELDS, &trashed);
        let version = DocumentVersionItem {
            id: Some(String::new()),
            number: Some(1),
            author: Some(PersonRef::Someone),
            saved_at: Some(String::new()),
            note: Some(String::new()),
            file_name: Some(String::new()),
            written_by: Some(crate::api::comments::WrittenByRef::blank()),
        };
        crate::lean::assert_fields_are_the_keys_of(&VERSION_FIELDS, &version);
    }
}
