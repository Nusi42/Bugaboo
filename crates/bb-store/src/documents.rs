//! The adapter of the document port (`bb_app::documents::DocumentStore`): the folders, documents
//! and versions of the documents of the projects (DOC-01, DOC-02, ADR-0051).
//!
//! A read of a folder is two statements, one for its folders and one for its documents, however
//! many it holds; a page with its newest version is one more (PERF-N1). The locks for editing of
//! files are in `locks.rs`, the documents past their keep period in `old.rs`.

mod locks;
mod numbers;
mod old;

use crate::document_sight::folder_sight_condition;
use bb_app::documents::DocumentStore;
use bb_app::keeping::OldCount;
use bb_app::search::SearchFailure;
use bb_core::document::{
    Document, DocumentAddress, DocumentVersion, EntryKind, FileLock, Folder, FolderTree,
    held_only_by, version_members,
};
use bb_core::document_restriction::DocumentSight;
use bb_core::document_search::{DocumentSearch, FoundEntry, HitPiece};
use bb_core::event::RecordKind;
use bb_core::files::PreviewStatus;
use bb_core::id::{DocumentId, DocumentVersionId, FolderId, ProjectId, UserId};
use bb_core::security_log::Digest;
use bb_core::text_index::FileText;
use bb_core::version::Version;
use jiff::Timestamp;
use sea_query::{Cond, Expr, ExprTrait as _, Order, Query, SelectStatement, SimpleExpr};

use crate::auth::AuthStorage;
use crate::db::{Row, StoredId, Transaction, to_micros};
use crate::error::StoreError;
use crate::keeping::trash_records::{
    TrashedKind, delete_version_traces, purge, trashed_document_projects,
};
use crate::locks::{LockClass, lock_key};
use crate::person_data::rewrite::forget_values_about;
use crate::schema::{Computed, DocumentRow, DocumentVersionRow, FolderRow};

pub(crate) const FOLDER_COLUMNS: [FolderRow; 12] = [
    FolderRow::Id,
    FolderRow::Address,
    FolderRow::Project,
    FolderRow::Parent,
    FolderRow::Name,
    FolderRow::MadeBy,
    FolderRow::MadeAt,
    FolderRow::ChangedBy,
    FolderRow::ChangedAt,
    FolderRow::DeletedAt,
    FolderRow::DeletedWith,
    FolderRow::Version,
];

pub(crate) const DOCUMENT_COLUMNS: [DocumentRow; 13] = [
    DocumentRow::Id,
    DocumentRow::Address,
    DocumentRow::Project,
    DocumentRow::Folder,
    DocumentRow::Kind,
    DocumentRow::Name,
    DocumentRow::MadeBy,
    DocumentRow::MadeAt,
    DocumentRow::ChangedBy,
    DocumentRow::ChangedAt,
    DocumentRow::DeletedAt,
    DocumentRow::DeletedWith,
    DocumentRow::Version,
];

const VERSION_COLUMNS: [DocumentVersionRow; 11] = [
    DocumentVersionRow::Id,
    DocumentVersionRow::Document,
    DocumentVersionRow::RecordVersion,
    DocumentVersionRow::Author,
    DocumentVersionRow::SavedAt,
    DocumentVersionRow::Note,
    DocumentVersionRow::Text,
    DocumentVersionRow::File,
    DocumentVersionRow::FileName,
    DocumentVersionRow::Preview,
    DocumentVersionRow::Number,
];

fn folder_select() -> SelectStatement {
    let mut select = Query::select();
    select.columns(FOLDER_COLUMNS).from(FolderRow::Table);
    select
}

fn document_select() -> SelectStatement {
    let mut select = Query::select();
    select.columns(DOCUMENT_COLUMNS).from(DocumentRow::Table);
    select
}

pub(crate) fn version_select() -> SelectStatement {
    let mut select = Query::select();
    select
        .columns(VERSION_COLUMNS)
        .from(DocumentVersionRow::Table);
    select
}

fn address(row: &Row, column: impl sea_query::Iden + Copy) -> Result<DocumentAddress, StoreError> {
    row.get::<String>(column)?
        .parse()
        .map_err(|_| StoreError::Corrupt("the address of a document"))
}

fn read_folder(row: &Row) -> Result<Folder, StoreError> {
    Ok(Folder {
        id: row.id::<FolderId>(FolderRow::Id)?,
        address: address(row, FolderRow::Address)?,
        project: row.id::<ProjectId>(FolderRow::Project)?,
        parent: row.optional_id::<FolderId>(FolderRow::Parent)?,
        name: row.get(FolderRow::Name)?,
        made_by: row.id::<UserId>(FolderRow::MadeBy)?,
        made_at: row.time(FolderRow::MadeAt)?,
        changed_by: row.id::<UserId>(FolderRow::ChangedBy)?,
        changed_at: row.time(FolderRow::ChangedAt)?,
        deleted_at: row.optional_time(FolderRow::DeletedAt)?,
        deleted_with: row.optional_id::<FolderId>(FolderRow::DeletedWith)?,
        version: row.get(FolderRow::Version)?,
    })
}

pub(crate) fn read_document(row: &Row) -> Result<Document, StoreError> {
    let kind = EntryKind::from_code(&row.get::<String>(DocumentRow::Kind)?)
        .filter(|kind| kind.is_document())
        .ok_or(StoreError::Corrupt("the kind of a document"))?;
    Ok(Document {
        id: row.id::<DocumentId>(DocumentRow::Id)?,
        address: address(row, DocumentRow::Address)?,
        project: row.id::<ProjectId>(DocumentRow::Project)?,
        folder: row.optional_id::<FolderId>(DocumentRow::Folder)?,
        kind,
        name: row.get(DocumentRow::Name)?,
        made_by: row.id::<UserId>(DocumentRow::MadeBy)?,
        made_at: row.time(DocumentRow::MadeAt)?,
        changed_by: row.id::<UserId>(DocumentRow::ChangedBy)?,
        changed_at: row.time(DocumentRow::ChangedAt)?,
        deleted_at: row.optional_time(DocumentRow::DeletedAt)?,
        deleted_with: row.optional_id::<FolderId>(DocumentRow::DeletedWith)?,
        version: row.get(DocumentRow::Version)?,
    })
}

pub(crate) fn read_version(row: &Row) -> Result<DocumentVersion, StoreError> {
    let file = row
        .get::<Option<Vec<u8>>>(DocumentVersionRow::File)?
        .map(|bytes| Digest::from_slice(&bytes).ok_or(StoreError::Corrupt("a file hash")))
        .transpose()?;
    Ok(DocumentVersion {
        id: row.id::<DocumentVersionId>(DocumentVersionRow::Id)?,
        document: row.id::<DocumentId>(DocumentVersionRow::Document)?,
        record_version: row.get(DocumentVersionRow::RecordVersion)?,
        author: row.id::<UserId>(DocumentVersionRow::Author)?,
        saved_at: row.time(DocumentVersionRow::SavedAt)?,
        note: row.get(DocumentVersionRow::Note)?,
        text: row.get(DocumentVersionRow::Text)?,
        file,
        file_name: row.get(DocumentVersionRow::FileName)?,
        preview: PreviewStatus::from_code(&row.get::<String>(DocumentVersionRow::Preview)?)
            .ok_or(StoreError::Corrupt("a preview state"))?,
        number: row.get(DocumentVersionRow::Number)?,
    })
}

/// The condition that a column holds `folder`, or is empty for the top.
fn in_folder(
    column: impl sea_query::Iden + Copy + 'static,
    folder: Option<FolderId>,
) -> SimpleExpr {
    match folder {
        Some(folder) => Expr::col(column).eq(folder.stored()),
        None => Expr::col(column).is_null(),
    }
}

async fn folders_where(
    transaction: &mut Transaction,
    select: &SelectStatement,
) -> Result<Vec<Folder>, StoreError> {
    transaction
        .fetch_all(select)
        .await?
        .iter()
        .map(read_folder)
        .collect()
}

async fn documents_where(
    transaction: &mut Transaction,
    select: &SelectStatement,
) -> Result<Vec<Document>, StoreError> {
    transaction
        .fetch_all(select)
        .await?
        .iter()
        .map(read_document)
        .collect()
}

/// The values of a folder in the order of [`FOLDER_COLUMNS`].
pub(crate) fn folder_values(folder: &Folder) -> [SimpleExpr; 12] {
    [
        Expr::val(folder.id.stored()),
        Expr::val(folder.address.as_str()),
        Expr::val(folder.project.stored()),
        Expr::val(folder.parent.map(StoredId::stored)),
        Expr::val(folder.name.as_str()),
        Expr::val(folder.made_by.stored()),
        Expr::val(to_micros(folder.made_at)),
        Expr::val(folder.changed_by.stored()),
        Expr::val(to_micros(folder.changed_at)),
        Expr::val(folder.deleted_at.map(to_micros)),
        Expr::val(folder.deleted_with.map(StoredId::stored)),
        Expr::val(folder.version),
    ]
}

/// The values of a document in the order of [`DOCUMENT_COLUMNS`].
pub(crate) fn document_values(document: &Document) -> [SimpleExpr; 13] {
    [
        Expr::val(document.id.stored()),
        Expr::val(document.address.as_str()),
        Expr::val(document.project.stored()),
        Expr::val(document.folder.map(StoredId::stored)),
        Expr::val(document.kind.code()),
        Expr::val(document.name.as_str()),
        Expr::val(document.made_by.stored()),
        Expr::val(to_micros(document.made_at)),
        Expr::val(document.changed_by.stored()),
        Expr::val(to_micros(document.changed_at)),
        Expr::val(document.deleted_at.map(to_micros)),
        Expr::val(document.deleted_with.map(StoredId::stored)),
        Expr::val(document.version),
    ]
}

/// Whether a read of the folders of a project takes those in the trash too.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trashed {
    /// Only the folders outside the trash: where something may go (a move, a delete).
    LeftOut,
    /// Every folder: where a restriction above a folder or document is found, also in the trash.
    Kept,
}

/// Where the folders of the project sit, by their IDs: the one read of the tree of a project.
pub(crate) async fn folder_places(
    transaction: &mut Transaction,
    projects: &[ProjectId],
    trashed: Trashed,
) -> Result<FolderTree, StoreError> {
    if projects.is_empty() {
        return Ok(FolderTree::new());
    }
    let mut select = Query::select();
    select
        .columns([FolderRow::Id, FolderRow::Parent])
        .from(FolderRow::Table)
        .and_where(
            Expr::col(FolderRow::Project).is_in(projects.iter().map(|project| project.stored())),
        );
    if trashed == Trashed::LeftOut {
        select.and_where(Expr::col(FolderRow::DeletedAt).is_null());
    }
    transaction
        .fetch_all(&select)
        .await?
        .iter()
        .map(|row| {
            Ok((
                row.id::<FolderId>(FolderRow::Id)?,
                row.optional_id::<FolderId>(FolderRow::Parent)?,
            ))
        })
        .collect()
}

/// The folders directly in `parent` (none: at the top) that are not in the trash and that `which`
/// takes: the one statement of the children of a folder, for its project (the names and the room
/// of a place) or for a reader (the condition of sight, `document_sight.rs`).
pub(crate) async fn child_folders_where(
    transaction: &mut Transaction,
    parent: Option<FolderId>,
    which: Cond,
) -> Result<Vec<Folder>, StoreError> {
    let mut select = folder_select();
    select
        .cond_where(which)
        .and_where(in_folder(FolderRow::Parent, parent))
        .and_where(Expr::col(FolderRow::DeletedAt).is_null())
        .order_by(FolderRow::Id, Order::Asc);
    folders_where(transaction, &select).await
}

/// The documents directly in `folder` (none: at the top) that are not in the trash and that
/// `which` takes, as [`child_folders_where`] for folders.
pub(crate) async fn child_documents_where(
    transaction: &mut Transaction,
    folder: Option<FolderId>,
    which: Cond,
) -> Result<Vec<Document>, StoreError> {
    let mut select = document_select();
    select
        .cond_where(which)
        .and_where(in_folder(DocumentRow::Folder, folder))
        .and_where(Expr::col(DocumentRow::DeletedAt).is_null())
        .order_by(DocumentRow::Id, Order::Asc);
    documents_where(transaction, &select).await
}

impl DocumentStore for AuthStorage {
    async fn folder_at_in(
        transaction: &mut Transaction,
        project: ProjectId,
        address: DocumentAddress,
    ) -> Result<Option<Folder>, StoreError> {
        let mut select = folder_select();
        select
            .and_where(Expr::col(FolderRow::Project).eq(project.stored()))
            .and_where(Expr::col(FolderRow::Address).eq(address.as_str()));
        transaction
            .fetch_optional(&select)
            .await?
            .as_ref()
            .map(read_folder)
            .transpose()
    }

    async fn document_at_in(
        transaction: &mut Transaction,
        project: ProjectId,
        address: DocumentAddress,
    ) -> Result<Option<Document>, StoreError> {
        let mut select = document_select();
        select
            .and_where(Expr::col(DocumentRow::Project).eq(project.stored()))
            .and_where(Expr::col(DocumentRow::Address).eq(address.as_str()));
        transaction
            .fetch_optional(&select)
            .await?
            .as_ref()
            .map(read_document)
            .transpose()
    }

    async fn folder_by_id_in(
        transaction: &mut Transaction,
        id: FolderId,
    ) -> Result<Option<Folder>, StoreError> {
        let mut select = folder_select();
        select.and_where(Expr::col(FolderRow::Id).eq(id.stored()));
        transaction
            .fetch_optional(&select)
            .await?
            .as_ref()
            .map(read_folder)
            .transpose()
    }

    async fn document_by_id_in(
        transaction: &mut Transaction,
        id: DocumentId,
    ) -> Result<Option<Document>, StoreError> {
        let mut select = document_select();
        select.and_where(Expr::col(DocumentRow::Id).eq(id.stored()));
        transaction
            .fetch_optional(&select)
            .await?
            .as_ref()
            .map(read_document)
            .transpose()
    }

    async fn child_folders_in(
        transaction: &mut Transaction,
        project: ProjectId,
        parent: Option<FolderId>,
    ) -> Result<Vec<Folder>, StoreError> {
        let of_project = Cond::all().add(Expr::col(FolderRow::Project).eq(project.stored()));
        child_folders_where(transaction, parent, of_project).await
    }

    async fn child_documents_in(
        transaction: &mut Transaction,
        project: ProjectId,
        folder: Option<FolderId>,
    ) -> Result<Vec<Document>, StoreError> {
        let of_project = Cond::all().add(Expr::col(DocumentRow::Project).eq(project.stored()));
        child_documents_where(transaction, folder, of_project).await
    }

    async fn newest_version_in(
        transaction: &mut Transaction,
        document: DocumentId,
    ) -> Result<Option<DocumentVersion>, StoreError> {
        let mut select = version_select();
        select
            .and_where(Expr::col(DocumentVersionRow::Document).eq(document.stored()))
            .order_by(DocumentVersionRow::RecordVersion, Order::Desc)
            .limit(1);
        transaction
            .fetch_optional(&select)
            .await?
            .as_ref()
            .map(read_version)
            .transpose()
    }

    async fn document_version_in(
        transaction: &mut Transaction,
        id: DocumentVersionId,
    ) -> Result<Option<DocumentVersion>, StoreError> {
        let mut select = version_select();
        select.and_where(Expr::col(DocumentVersionRow::Id).eq(id.stored()));
        transaction
            .fetch_optional(&select)
            .await?
            .as_ref()
            .map(read_version)
            .transpose()
    }

    async fn folder_tree_in(
        transaction: &mut Transaction,
        project: ProjectId,
    ) -> Result<FolderTree, StoreError> {
        folder_places(transaction, &[project], Trashed::LeftOut).await
    }

    async fn address_taken_in(
        transaction: &mut Transaction,
        project: ProjectId,
        address: DocumentAddress,
    ) -> Result<bool, StoreError> {
        let mut folder = Query::select();
        folder
            .expr(Expr::val(1))
            .from(FolderRow::Table)
            .and_where(Expr::col(FolderRow::Project).eq(project.stored()))
            .and_where(Expr::col(FolderRow::Address).eq(address.as_str()))
            .limit(1);
        if transaction.fetch_optional(&folder).await?.is_some() {
            return Ok(true);
        }
        let mut document = Query::select();
        document
            .expr(Expr::val(1))
            .from(DocumentRow::Table)
            .and_where(Expr::col(DocumentRow::Project).eq(project.stored()))
            .and_where(Expr::col(DocumentRow::Address).eq(address.as_str()))
            .limit(1);
        Ok(transaction.fetch_optional(&document).await?.is_some())
    }

    async fn versions_of(
        &self,
        document: DocumentId,
        before: Option<i64>,
        limit: u64,
    ) -> Result<Vec<DocumentVersion>, StoreError> {
        let mut select = version_select();
        select
            .and_where(Expr::col(DocumentVersionRow::Document).eq(document.stored()))
            .order_by(DocumentVersionRow::RecordVersion, Order::Desc)
            .limit(limit);
        if let Some(before) = before {
            select.and_where(Expr::col(DocumentVersionRow::RecordVersion).lt(before));
        }
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_version)
            .collect()
    }

    async fn set_version_preview(
        &self,
        id: DocumentVersionId,
        state: PreviewStatus,
    ) -> Result<bool, StoreError> {
        let mut update = Query::update();
        update
            .table(DocumentVersionRow::Table)
            .value(DocumentVersionRow::Preview, state.code())
            .and_where(Expr::col(DocumentVersionRow::Id).eq(id.stored()));
        Ok(self.database().execute(&update).await? > 0)
    }

    async fn purge_trashed_documents(
        &self,
        before: Timestamp,
        projects: &[(ProjectId, Option<Timestamp>)],
        limit: u64,
    ) -> Result<u64, StoreError> {
        purge(
            self.database(),
            &TrashedKind::OF_DOCUMENTS,
            (before, projects),
            limit,
        )
        .await
    }

    async fn projects_with_trashed_documents(
        &self,
        before: Timestamp,
    ) -> Result<Vec<ProjectId>, StoreError> {
        trashed_document_projects(self.database(), before).await
    }

    async fn search_documents(
        &self,
        search: &DocumentSearch,
    ) -> Result<Vec<FoundEntry>, SearchFailure> {
        crate::document_search::search_documents(self.database(), search).await
    }

    async fn pieces_of(
        &self,
        hits: &[FoundEntry],
        search: (&str, std::time::Instant),
    ) -> Result<Vec<HitPiece>, SearchFailure> {
        crate::document_search::pieces_of(self.database(), hits, search).await
    }

    async fn folders_above(
        &self,
        parents: Vec<FolderId>,
        (sights, began): (&[DocumentSight], std::time::Instant),
    ) -> Result<Vec<Folder>, SearchFailure> {
        let mut found: Vec<Folder> = Vec::new();
        let mut level = parents;
        level.sort();
        level.dedup();
        while !level.is_empty() {
            let mut select = folder_select();
            select
                .and_where(
                    Expr::col((FolderRow::Table, FolderRow::Id))
                        .is_in(level.iter().map(|folder| folder.stored())),
                )
                .cond_where(Cond::all().add(folder_sight_condition(sights)))
                .and_where(Expr::col((FolderRow::Table, FolderRow::DeletedAt)).is_null());
            let folders = self
                .database()
                .fetch_all_within(&select, crate::search::time_left(began)?)
                .await
                .map_err(crate::search::stopped)?
                .iter()
                .map(read_folder)
                .collect::<Result<Vec<_>, _>>()
                .map_err(crate::search::failed)?;
            let mut next: Vec<FolderId> = folders
                .iter()
                .filter_map(|folder| folder.parent)
                .filter(|parent| !found.iter().any(|each| each.id == *parent))
                .collect();
            next.sort();
            next.dedup();
            found.extend(folders);
            level = next;
        }
        Ok(found)
    }

    async fn newest_files_without_text(&self) -> Result<Vec<Digest>, StoreError> {
        crate::document_search::newest_files_without_text(self.database()).await
    }

    async fn file_text(&self, hash: Digest) -> Result<Option<FileText>, StoreError> {
        crate::document_search::file_text(self.database(), hash).await
    }

    async fn store_file_text(&self, text: &FileText) -> Result<(), StoreError> {
        crate::document_search::store_file_text(self.database(), text).await
    }

    async fn file_locks_over(
        &self,
        now: Timestamp,
        limit: u64,
    ) -> Result<Vec<FileLock>, StoreError> {
        let mut reader = self.database();
        locks::over(&mut reader, now, limit).await
    }

    async fn old_documents(
        &self,
        sight: &DocumentSight,
        before: Timestamp,
    ) -> Result<Vec<OldCount>, StoreError> {
        let mut reader = self.database();
        old::count(&mut reader, sight, before).await
    }

    async fn file_lock_in(
        transaction: &mut Transaction,
        document: DocumentId,
    ) -> Result<Option<FileLock>, StoreError> {
        locks::of_file(transaction, document).await
    }

    async fn version_numbered_in(
        transaction: &mut Transaction,
        document: DocumentId,
        number: i64,
    ) -> Result<Option<DocumentVersion>, StoreError> {
        let mut select = version_select();
        select
            .and_where(Expr::col(DocumentVersionRow::Document).eq(document.stored()))
            .and_where(Expr::col(DocumentVersionRow::Number).eq(number));
        transaction
            .fetch_optional(&select)
            .await?
            .as_ref()
            .map(read_version)
            .transpose()
    }

    async fn files_locked_by_others(
        transaction: &mut Transaction,
        folders: Vec<FolderId>,
        person: UserId,
    ) -> Result<u64, StoreError> {
        locks::by_others_in(transaction, folders, person).await
    }

    async fn insert_file_lock(
        transaction: &mut Transaction,
        lock: &FileLock,
    ) -> Result<bool, StoreError> {
        locks::insert(transaction, lock).await
    }

    async fn delete_file_lock(
        transaction: &mut Transaction,
        document: DocumentId,
    ) -> Result<bool, StoreError> {
        locks::delete(transaction, document).await
    }

    async fn end_file_locks_of(
        transaction: &mut Transaction,
        person: UserId,
    ) -> Result<Vec<FileLock>, StoreError> {
        locks::end_of(transaction, person).await
    }

    async fn delete_document_version(
        transaction: &mut Transaction,
        version: &DocumentVersion,
    ) -> Result<bool, StoreError> {
        let mut this = Query::select();
        this.expr(Expr::val(version.id.stored()));
        delete_version_traces(transaction, &this).await?;
        let mut delete = Query::delete();
        delete
            .from_table(DocumentVersionRow::Table)
            .and_where(Expr::col(DocumentVersionRow::Id).eq(version.id.stored()));
        if transaction.execute(&delete).await? == 0 {
            return Ok(false);
        }
        let mut staying = version_select();
        staying.and_where(Expr::col(DocumentVersionRow::Document).eq(version.document.stored()));
        let staying = transaction
            .fetch_all(&staying)
            .await?
            .iter()
            .map(read_version)
            .collect::<Result<Vec<_>, _>>()?;
        let name = Self::document_by_id_in(transaction, version.document)
            .await?
            .map(|document| document.name)
            .unwrap_or_default();
        let values: Vec<serde_json::Value> = held_only_by(version, &staying, &name)
            .into_iter()
            .map(serde_json::Value::String)
            .collect();
        let record = bb_core::event::EntityRef {
            kind: RecordKind::Document.into(),
            id: version.document.into(),
        };
        forget_values_about(transaction, &record, (&version_members::ALL, &values)).await?;
        Ok(true)
    }

    async fn delete_old_documents(
        transaction: &mut Transaction,
        sight: &DocumentSight,
        before: Timestamp,
        person: Option<UserId>,
        limit: u64,
    ) -> Result<Vec<OldCount>, StoreError> {
        old::delete(transaction, sight, before, person, limit).await
    }

    async fn lock_documents(
        transaction: &mut Transaction,
        project: ProjectId,
    ) -> Result<(), StoreError> {
        transaction
            .advisory_lock(LockClass::Documents, lock_key(project.to_bytes()))
            .await
    }

    async fn documents_outside_trash(
        transaction: &mut Transaction,
        project: ProjectId,
    ) -> Result<u64, StoreError> {
        let mut select = Query::select();
        select
            .expr_as(Expr::col(DocumentRow::Id).count(), Computed::Total)
            .from(DocumentRow::Table)
            .and_where(Expr::col(DocumentRow::Project).eq(project.stored()))
            .and_where(Expr::col(DocumentRow::DeletedAt).is_null());
        match transaction.fetch_optional(&select).await? {
            Some(row) => u64::try_from(row.get::<i64>(Computed::Total)?)
                .map_err(|_| StoreError::Corrupt("a count")),
            None => Ok(0),
        }
    }

    async fn insert_folder(
        transaction: &mut Transaction,
        folder: &Folder,
    ) -> Result<(), StoreError> {
        let mut insert = Query::insert();
        insert
            .into_table(FolderRow::Table)
            .columns(FOLDER_COLUMNS)
            .values(folder_values(folder))
            .map_err(|_| StoreError::Corrupt("a folder"))?;
        transaction.execute(&insert).await?;
        Ok(())
    }

    async fn insert_document(
        transaction: &mut Transaction,
        document: &Document,
    ) -> Result<(), StoreError> {
        let mut insert = Query::insert();
        insert
            .into_table(DocumentRow::Table)
            .columns(DOCUMENT_COLUMNS)
            .values(document_values(document))
            .map_err(|_| StoreError::Corrupt("a document"))?;
        transaction.execute(&insert).await?;
        Ok(())
    }

    async fn insert_document_version(
        transaction: &mut Transaction,
        version: &DocumentVersion,
    ) -> Result<(), StoreError> {
        numbers::insert_version(transaction, version).await
    }

    async fn update_folder(
        transaction: &mut Transaction,
        folder: &Folder,
        version: Version,
    ) -> Result<bool, StoreError> {
        let mut update = Query::update();
        update
            .table(FolderRow::Table)
            .value(FolderRow::Parent, folder.parent.map(StoredId::stored))
            .value(FolderRow::Name, folder.name.as_str())
            .value(FolderRow::ChangedBy, folder.changed_by.stored())
            .value(FolderRow::ChangedAt, to_micros(folder.changed_at))
            .value(FolderRow::DeletedAt, folder.deleted_at.map(to_micros))
            .value(
                FolderRow::DeletedWith,
                folder.deleted_with.map(StoredId::stored),
            )
            .value(FolderRow::Version, version.get() + 1)
            .and_where(Expr::col(FolderRow::Id).eq(folder.id.stored()))
            .and_where(Expr::col(FolderRow::Version).eq(version.get()));
        Ok(transaction.execute(&update).await? > 0)
    }

    async fn update_document(
        transaction: &mut Transaction,
        document: &Document,
        version: Version,
    ) -> Result<bool, StoreError> {
        let mut update = Query::update();
        update
            .table(DocumentRow::Table)
            .value(DocumentRow::Folder, document.folder.map(StoredId::stored))
            .value(DocumentRow::Name, document.name.as_str())
            .value(DocumentRow::ChangedBy, document.changed_by.stored())
            .value(DocumentRow::ChangedAt, to_micros(document.changed_at))
            .value(DocumentRow::DeletedAt, document.deleted_at.map(to_micros))
            .value(
                DocumentRow::DeletedWith,
                document.deleted_with.map(StoredId::stored),
            )
            .value(DocumentRow::Version, version.get() + 1)
            .and_where(Expr::col(DocumentRow::Id).eq(document.id.stored()))
            .and_where(Expr::col(DocumentRow::Version).eq(version.get()));
        Ok(transaction.execute(&update).await? > 0)
    }

    async fn trash_with_folder(
        transaction: &mut Transaction,
        root: FolderId,
        inside: Vec<FolderId>,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        let inside: Vec<Vec<u8>> = inside.iter().map(|folder| folder.stored()).collect();
        let mut holders = inside.clone();
        holders.push(root.stored());
        if !inside.is_empty() {
            let mut folders = Query::update();
            folders
                .table(FolderRow::Table)
                .value(FolderRow::DeletedAt, to_micros(at))
                .value(FolderRow::DeletedWith, root.stored())
                .value(FolderRow::Version, Expr::col(FolderRow::Version).add(1))
                .and_where(Expr::col(FolderRow::Id).is_in(inside))
                .and_where(Expr::col(FolderRow::DeletedAt).is_null());
            transaction.execute(&folders).await?;
        }
        let mut documents = Query::update();
        documents
            .table(DocumentRow::Table)
            .value(DocumentRow::DeletedAt, to_micros(at))
            .value(DocumentRow::DeletedWith, root.stored())
            .value(DocumentRow::Version, Expr::col(DocumentRow::Version).add(1))
            .and_where(Expr::col(DocumentRow::Folder).is_in(holders))
            .and_where(Expr::col(DocumentRow::DeletedAt).is_null());
        transaction.execute(&documents).await?;
        Ok(())
    }

    async fn restore_with_folder(
        transaction: &mut Transaction,
        root: FolderId,
    ) -> Result<(), StoreError> {
        let mut folders = Query::update();
        folders
            .table(FolderRow::Table)
            .value(FolderRow::DeletedAt, Option::<i64>::None)
            .value(FolderRow::DeletedWith, Option::<Vec<u8>>::None)
            .value(FolderRow::Version, Expr::col(FolderRow::Version).add(1))
            .and_where(Expr::col(FolderRow::DeletedWith).eq(root.stored()));
        transaction.execute(&folders).await?;
        let mut documents = Query::update();
        documents
            .table(DocumentRow::Table)
            .value(DocumentRow::DeletedAt, Option::<i64>::None)
            .value(DocumentRow::DeletedWith, Option::<Vec<u8>>::None)
            .value(DocumentRow::Version, Expr::col(DocumentRow::Version).add(1))
            .and_where(Expr::col(DocumentRow::DeletedWith).eq(root.stored()));
        transaction.execute(&documents).await?;
        Ok(())
    }
}
