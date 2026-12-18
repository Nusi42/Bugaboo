//! The adapter of the file port (`bb_app::files::AttachmentStore`): the rows of stored files,
//! attachments and uploads (ATT-01, ATT-02, ADR-0032). The bytes are in the `files/` folder, not
//! here.
//!
//! A file is stored once by its hash. The row of a file is deleted only by one statement that looks
//! for an attachment and a version of a document again, and both hold a foreign key to the file, so
//! a file that one points to can never be deleted, whatever the order of two jobs.

use bb_app::files::AttachmentStore;
use bb_core::event::RecordKind;
use bb_core::files::{Attachment, MediaType, PreviewStatus, StoredFile, Upload};
use bb_core::id::{
    AttachmentId, CommentId, DocumentId, FolderId, IssueId, ProjectId, UploadId, UserId,
};
use bb_core::security_log::Digest;
use jiff::Timestamp;
use sea_query::{Condition, Expr, ExprTrait as _, Func, Order, Query, SelectStatement};

use crate::auth::AuthStorage;
use crate::db::{Database, Row, StoredId, Transaction, to_micros};
use crate::error::StoreError;
use crate::keeping::{events_about, forget_events, hold_trashed};
use crate::locks::{LockClass, lock_key};
use crate::schema::{AttachmentRow, DocumentVersionRow, StoredFileRow, UploadRow};
use crate::search::bigint;

fn digest(row: &Row, column: StoredFileRow) -> Result<Digest, StoreError> {
    Digest::from_slice(&row.get::<Vec<u8>>(column)?).ok_or(StoreError::Corrupt("a file hash"))
}

fn stored_file_select() -> SelectStatement {
    let mut select = Query::select();
    select
        .columns([
            StoredFileRow::Hash,
            StoredFileRow::Size,
            StoredFileRow::MediaType,
            StoredFileRow::Preview,
            StoredFileRow::CreatedAt,
        ])
        .from(StoredFileRow::Table);
    select
}

fn read_stored_file(row: &Row) -> Result<StoredFile, StoreError> {
    Ok(StoredFile {
        hash: digest(row, StoredFileRow::Hash)?,
        size: row.get(StoredFileRow::Size)?,
        media_type: MediaType::new(&row.get::<String>(StoredFileRow::MediaType)?)
            .ok_or(StoreError::Corrupt("a file type"))?,
        preview: PreviewStatus::from_code(&row.get::<String>(StoredFileRow::Preview)?)
            .ok_or(StoreError::Corrupt("a preview state"))?,
        created_at: row.time(StoredFileRow::CreatedAt)?,
    })
}

pub(crate) fn attachment_select() -> SelectStatement {
    let mut select = Query::select();
    select
        .columns([
            AttachmentRow::Id,
            AttachmentRow::Issue,
            AttachmentRow::Comment,
            AttachmentRow::File,
            AttachmentRow::Name,
            AttachmentRow::AddedBy,
            AttachmentRow::AddedAt,
            AttachmentRow::DeletedAt,
            AttachmentRow::Preview,
            AttachmentRow::Version,
        ])
        .from(AttachmentRow::Table);
    select
}

pub(crate) fn read_attachment(row: &Row) -> Result<Attachment, StoreError> {
    Ok(Attachment {
        id: row.id::<AttachmentId>(AttachmentRow::Id)?,
        issue: row.id::<IssueId>(AttachmentRow::Issue)?,
        comment: row.optional_id::<CommentId>(AttachmentRow::Comment)?,
        file: Digest::from_slice(&row.get::<Vec<u8>>(AttachmentRow::File)?)
            .ok_or(StoreError::Corrupt("a file hash"))?,
        name: row.get(AttachmentRow::Name)?,
        added_by: row.id::<UserId>(AttachmentRow::AddedBy)?,
        added_at: row.time(AttachmentRow::AddedAt)?,
        deleted_at: row.optional_time(AttachmentRow::DeletedAt)?,
        preview: PreviewStatus::from_code(&row.get::<String>(AttachmentRow::Preview)?)
            .ok_or(StoreError::Corrupt("a preview state"))?,
        version: row.get(AttachmentRow::Version)?,
    })
}

fn upload_select() -> SelectStatement {
    let mut select = Query::select();
    select
        .columns([
            UploadRow::Id,
            UploadRow::Issue,
            UploadRow::Comment,
            UploadRow::Person,
            UploadRow::Name,
            UploadRow::Size,
            UploadRow::CreatedAt,
            UploadRow::UpdatedAt,
            UploadRow::Project,
            UploadRow::Folder,
            UploadRow::Document,
        ])
        .from(UploadRow::Table);
    select
}

fn read_upload(row: &Row) -> Result<Upload, StoreError> {
    Ok(Upload {
        id: row.id::<UploadId>(UploadRow::Id)?,
        issue: row.optional_id::<IssueId>(UploadRow::Issue)?,
        comment: row.optional_id::<CommentId>(UploadRow::Comment)?,
        project: row.optional_id::<ProjectId>(UploadRow::Project)?,
        folder: row.optional_id::<FolderId>(UploadRow::Folder)?,
        document: row.optional_id::<DocumentId>(UploadRow::Document)?,
        person: row.id::<UserId>(UploadRow::Person)?,
        name: row.get(UploadRow::Name)?,
        size: row.get(UploadRow::Size)?,
        created_at: row.time(UploadRow::CreatedAt)?,
        updated_at: row.time(UploadRow::UpdatedAt)?,
    })
}

/// The values of an attachment in the order of the columns of the insert below.
fn bytes_of(hash: Digest) -> Vec<u8> {
    hash.as_bytes().to_vec()
}

/// The files that no attachment and no version of a document points to (ADR-0032, amendment
/// 2026-12-04), in the trash or not.
fn pointed_to_by_nothing() -> Condition {
    let mut attachments = Query::select();
    attachments
        .column(AttachmentRow::File)
        .from(AttachmentRow::Table);
    let mut versions = Query::select();
    versions
        .column(DocumentVersionRow::File)
        .from(DocumentVersionRow::Table)
        .and_where(Expr::col(DocumentVersionRow::File).is_not_null());
    Condition::all()
        .add(Expr::col(StoredFileRow::Hash).not_in_subquery(attachments))
        .add(Expr::col(StoredFileRow::Hash).not_in_subquery(versions))
}

/// The files of an issue that are not in the trash, oldest first.
async fn live_attachments(
    database: &Database,
    issue: IssueId,
) -> Result<Vec<Attachment>, StoreError> {
    let mut select = attachment_select();
    select
        .and_where(Expr::col(AttachmentRow::Issue).eq(issue.stored()))
        .and_where(Expr::col(AttachmentRow::DeletedAt).is_null())
        .order_by(AttachmentRow::Id, Order::Asc);
    database
        .fetch_all(&select)
        .await?
        .iter()
        .map(read_attachment)
        .collect()
}

/// The query of the hashes of every stored file: what a backup copies and a move of the files
/// copies (ADR-0046, ADR-0052 decision 11).
pub(crate) fn stored_hashes() -> SelectStatement {
    let mut select = Query::select();
    select
        .column(StoredFileRow::Hash)
        .from(StoredFileRow::Table);
    select
}

/// The hash of a row of [`stored_hashes`].
pub(crate) fn read_hash(row: &Row) -> Result<Digest, StoreError> {
    let bytes: Vec<u8> = row.get(StoredFileRow::Hash)?;
    Digest::from_slice(&bytes).ok_or(StoreError::Corrupt("the hash of a file"))
}

/// The one column of the sum of the sizes of the stored files.
#[derive(Clone, Copy, sea_query::Iden)]
struct Bytes;

impl Database {
    /// How many bytes the stored files the database names take together: what a backup writes of
    /// them, besides their previews.
    ///
    /// # Errors
    /// Fails when the database fails.
    pub(crate) async fn stored_bytes(&self) -> Result<u64, StoreError> {
        let mut select = Query::select();
        select
            .expr_as(
                bigint(
                    Func::coalesce([
                        Func::sum(Expr::col(StoredFileRow::Size)).into(),
                        Expr::val(0_i64),
                    ])
                    .into(),
                ),
                Bytes,
            )
            .from(StoredFileRow::Table);
        let row = self
            .fetch_optional(&select)
            .await?
            .ok_or(StoreError::Corrupt("the sizes of the stored files"))?;
        let bytes: i64 = row.get(Bytes)?;
        Ok(u64::try_from(bytes).unwrap_or(0))
    }

    /// The hashes of every stored file the database names: what `bugaboo files move` copies and
    /// what the start looks at before it trusts a store (ADR-0052, decision 11).
    ///
    /// # Errors
    /// Fails when the database fails or a hash is unreadable.
    pub async fn stored_file_hashes(&self) -> Result<Vec<Digest>, StoreError> {
        self.fetch_all(&stored_hashes())
            .await?
            .iter()
            .map(read_hash)
            .collect()
    }

    /// Records a stored file without an upload: the tests of what names stored files (the move of
    /// the files, the start's look at the store) need some.
    ///
    /// # Errors
    /// Fails when the database fails.
    #[cfg(any(test, feature = "testing"))]
    pub async fn put_stored_file(&self, file: &StoredFile) -> Result<(), StoreError> {
        let mut transaction = self.begin().await?;
        AuthStorage::insert_stored_file(&mut transaction, file).await?;
        transaction.commit().await
    }

    /// The files of an issue that are not in the trash: what a check of a run of many people
    /// compares with what they added.
    ///
    /// # Errors
    /// Fails when the database fails or a row is unreadable.
    #[cfg(any(test, feature = "testing"))]
    pub async fn stored_attachments(&self, issue: IssueId) -> Result<Vec<Attachment>, StoreError> {
        live_attachments(self, issue).await
    }
}

impl AttachmentStore for AuthStorage {
    async fn attachment_in(
        transaction: &mut Transaction,
        id: AttachmentId,
    ) -> Result<Option<Attachment>, StoreError> {
        let mut select = attachment_select();
        select.and_where(Expr::col(AttachmentRow::Id).eq(id.stored()));
        transaction
            .fetch_optional(&select)
            .await?
            .as_ref()
            .map(read_attachment)
            .transpose()
    }

    async fn upload_in(
        transaction: &mut Transaction,
        id: UploadId,
    ) -> Result<Option<Upload>, StoreError> {
        let mut select = upload_select();
        select.and_where(Expr::col(UploadRow::Id).eq(id.stored()));
        transaction
            .fetch_optional(&select)
            .await?
            .as_ref()
            .map(read_upload)
            .transpose()
    }

    async fn stored_file_in(
        transaction: &mut Transaction,
        hash: Digest,
    ) -> Result<Option<StoredFile>, StoreError> {
        let mut select = stored_file_select();
        select.and_where(Expr::col(StoredFileRow::Hash).eq(bytes_of(hash)));
        transaction
            .fetch_optional(&select)
            .await?
            .as_ref()
            .map(read_stored_file)
            .transpose()
    }

    async fn attachments_of_issue(&self, issue: IssueId) -> Result<Vec<Attachment>, StoreError> {
        live_attachments(self.database(), issue).await
    }

    async fn attachments_by_ids(
        &self,
        ids: &[AttachmentId],
    ) -> Result<Vec<Attachment>, StoreError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut select = attachment_select();
        select.and_where(
            Expr::col(AttachmentRow::Id)
                .is_in(ids.iter().map(|id| id.stored()).collect::<Vec<_>>()),
        );
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_attachment)
            .collect()
    }

    async fn stored_files(&self, hashes: &[Digest]) -> Result<Vec<StoredFile>, StoreError> {
        if hashes.is_empty() {
            return Ok(Vec::new());
        }
        let mut select = stored_file_select();
        select.and_where(
            Expr::col(StoredFileRow::Hash)
                .is_in(hashes.iter().copied().map(bytes_of).collect::<Vec<_>>()),
        );
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_stored_file)
            .collect()
    }

    async fn attachment_count_of_issue(&self, issue: IssueId) -> Result<u64, StoreError> {
        let mut select = Query::select();
        select
            .expr_as(
                Expr::col(AttachmentRow::Id).count(),
                crate::schema::Computed::Total,
            )
            .from(AttachmentRow::Table)
            .and_where(Expr::col(AttachmentRow::Issue).eq(issue.stored()));
        match self.database().fetch_optional(&select).await? {
            Some(row) => u64::try_from(row.get::<i64>(crate::schema::Computed::Total)?)
                .map_err(|_| StoreError::Corrupt("a count")),
            None => Ok(0),
        }
    }

    async fn files_added_since(&self, person: UserId, since: Timestamp) -> Result<u64, StoreError> {
        let mut attachments = Query::select();
        attachments
            .expr_as(
                Expr::col(AttachmentRow::Id).count(),
                crate::schema::Computed::Total,
            )
            .from(AttachmentRow::Table)
            .and_where(Expr::col(AttachmentRow::AddedBy).eq(person.stored()))
            .and_where(Expr::col(AttachmentRow::AddedAt).gte(to_micros(since)));
        let mut versions = Query::select();
        versions
            .expr_as(
                Expr::col(DocumentVersionRow::Id).count(),
                crate::schema::Computed::Total,
            )
            .from(DocumentVersionRow::Table)
            .and_where(Expr::col(DocumentVersionRow::Author).eq(person.stored()))
            .and_where(Expr::col(DocumentVersionRow::File).is_not_null())
            .and_where(Expr::col(DocumentVersionRow::SavedAt).gte(to_micros(since)));
        let mut added = 0_u64;
        for select in [attachments, versions] {
            if let Some(row) = self.database().fetch_optional(&select).await? {
                added += u64::try_from(row.get::<i64>(crate::schema::Computed::Total)?)
                    .map_err(|_| StoreError::Corrupt("a count"))?;
            }
        }
        Ok(added)
    }

    async fn try_insert_upload(
        &self,
        upload: &Upload,
        open_max: u64,
        bytes_max: u64,
    ) -> Result<bool, StoreError> {
        let mut transaction = self.database().begin().await?;
        // The lock is named by the person.
        transaction
            .advisory_lock(LockClass::Uploads, lock_key(upload.person.to_bytes()))
            .await?;
        let mut select = Query::select();
        select
            .column(UploadRow::Size)
            .from(UploadRow::Table)
            .and_where(Expr::col(UploadRow::Person).eq(upload.person.stored()));
        let open = transaction.fetch_all(&select).await?;
        let mut declared = u64::try_from(upload.size).unwrap_or(u64::MAX);
        for row in &open {
            declared = declared
                .saturating_add(u64::try_from(row.get::<i64>(UploadRow::Size)?).unwrap_or(0));
        }
        if u64::try_from(open.len()).unwrap_or(u64::MAX) >= open_max || declared > bytes_max {
            return Ok(false);
        }
        let mut insert = Query::insert();
        insert
            .into_table(UploadRow::Table)
            .columns([
                UploadRow::Id,
                UploadRow::Issue,
                UploadRow::Comment,
                UploadRow::Person,
                UploadRow::Name,
                UploadRow::Size,
                UploadRow::CreatedAt,
                UploadRow::UpdatedAt,
                UploadRow::Project,
                UploadRow::Folder,
                UploadRow::Document,
            ])
            .values([
                Expr::val(upload.id.stored()),
                Expr::val(upload.issue.map(StoredId::stored)),
                Expr::val(upload.comment.map(StoredId::stored)),
                Expr::val(upload.person.stored()),
                Expr::val(upload.name.as_str()),
                Expr::val(upload.size),
                Expr::val(to_micros(upload.created_at)),
                Expr::val(to_micros(upload.updated_at)),
                Expr::val(upload.project.map(StoredId::stored)),
                Expr::val(upload.folder.map(StoredId::stored)),
                Expr::val(upload.document.map(StoredId::stored)),
            ])
            .map_err(|_| StoreError::Corrupt("an upload"))?;
        transaction.execute(&insert).await?;
        transaction.commit().await?;
        Ok(true)
    }

    async fn uploads_untouched_since(
        &self,
        before: Timestamp,
        limit: u64,
    ) -> Result<Vec<Upload>, StoreError> {
        let mut select = upload_select();
        select
            .and_where(Expr::col(UploadRow::UpdatedAt).lt(to_micros(before)))
            .order_by(UploadRow::UpdatedAt, Order::Asc)
            .limit(limit);
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_upload)
            .collect()
    }

    async fn touch_upload(&self, id: UploadId, at: Timestamp) -> Result<(), StoreError> {
        let mut update = Query::update();
        update
            .table(UploadRow::Table)
            .value(UploadRow::UpdatedAt, to_micros(at))
            .and_where(Expr::col(UploadRow::Id).eq(id.stored()));
        self.database().execute(&update).await.map(|_| ())
    }

    async fn delete_upload_row(&self, id: UploadId) -> Result<bool, StoreError> {
        let mut delete = Query::delete();
        delete
            .from_table(UploadRow::Table)
            .and_where(Expr::col(UploadRow::Id).eq(id.stored()));
        Ok(self.database().execute(&delete).await? > 0)
    }

    async fn set_preview_status(
        &self,
        hash: Digest,
        state: PreviewStatus,
    ) -> Result<bool, StoreError> {
        let mut update = Query::update();
        update
            .table(StoredFileRow::Table)
            .value(StoredFileRow::Preview, state.code())
            .and_where(Expr::col(StoredFileRow::Hash).eq(bytes_of(hash)));
        Ok(self.database().execute(&update).await? > 0)
    }

    async fn set_attachment_preview(
        &self,
        id: AttachmentId,
        state: PreviewStatus,
    ) -> Result<bool, StoreError> {
        let mut update = Query::update();
        update
            .table(AttachmentRow::Table)
            .value(AttachmentRow::Preview, state.code())
            .and_where(Expr::col(AttachmentRow::Id).eq(id.stored()));
        Ok(self.database().execute(&update).await? > 0)
    }

    async fn purge_trashed_attachments(
        &self,
        before: Timestamp,
        limit: u64,
    ) -> Result<u64, StoreError> {
        // The ones to delete are chosen and held first, so a limit holds on both databases, every
        // statement of the change finds the same ones and one taken out of the trash meanwhile stays.
        let mut transaction = self.database().begin().await?;
        let chosen = hold_trashed(
            &mut transaction,
            AttachmentRow::Table,
            (AttachmentRow::Id, AttachmentRow::DeletedAt),
            Condition::all(),
            before,
            limit,
        )
        .await?;
        let mut doomed = Query::select();
        doomed
            .column(AttachmentRow::Id)
            .from(AttachmentRow::Table)
            .and_where(Expr::col(AttachmentRow::Id).is_in(chosen));
        let deleted = delete_attachments(&mut transaction, &doomed).await?;
        transaction.commit().await?;
        Ok(deleted)
    }

    async fn unreferenced_files(&self, limit: u64) -> Result<Vec<StoredFile>, StoreError> {
        let mut select = stored_file_select();
        select
            .cond_where(pointed_to_by_nothing())
            .order_by(StoredFileRow::CreatedAt, Order::Asc)
            .limit(limit);
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_stored_file)
            .collect()
    }

    async fn delete_unreferenced_file(&self, hash: Digest) -> Result<bool, StoreError> {
        let mut delete = Query::delete();
        delete
            .from_table(StoredFileRow::Table)
            .and_where(Expr::col(StoredFileRow::Hash).eq(bytes_of(hash)))
            .cond_where(pointed_to_by_nothing());
        Ok(self.database().execute(&delete).await? > 0)
    }

    async fn lock_issue_files(
        transaction: &mut Transaction,
        issue: IssueId,
    ) -> Result<(), StoreError> {
        // The lock is named by the issue.
        transaction
            .advisory_lock(LockClass::IssueFiles, lock_key(issue.to_bytes()))
            .await
    }

    async fn attachment_count_in_change(
        transaction: &mut Transaction,
        issue: IssueId,
    ) -> Result<u64, StoreError> {
        let mut select = Query::select();
        select
            .expr_as(
                Expr::col(AttachmentRow::Id).count(),
                crate::schema::Computed::Total,
            )
            .from(AttachmentRow::Table)
            .and_where(Expr::col(AttachmentRow::Issue).eq(issue.stored()));
        match transaction.fetch_optional(&select).await? {
            Some(row) => u64::try_from(row.get::<i64>(crate::schema::Computed::Total)?)
                .map_err(|_| StoreError::Corrupt("a count")),
            None => Ok(0),
        }
    }

    async fn delete_upload(
        transaction: &mut Transaction,
        id: UploadId,
    ) -> Result<bool, StoreError> {
        let mut delete = Query::delete();
        delete
            .from_table(UploadRow::Table)
            .and_where(Expr::col(UploadRow::Id).eq(id.stored()));
        Ok(transaction.execute(&delete).await? > 0)
    }

    async fn insert_stored_file(
        transaction: &mut Transaction,
        file: &StoredFile,
    ) -> Result<bool, StoreError> {
        if Self::stored_file_in(transaction, file.hash)
            .await?
            .is_some()
        {
            return Ok(false);
        }
        let mut insert = Query::insert();
        insert
            .into_table(StoredFileRow::Table)
            .columns([
                StoredFileRow::Hash,
                StoredFileRow::Size,
                StoredFileRow::MediaType,
                StoredFileRow::Preview,
                StoredFileRow::CreatedAt,
            ])
            .values([
                Expr::val(bytes_of(file.hash)),
                Expr::val(file.size),
                Expr::val(file.media_type.as_str()),
                Expr::val(file.preview.code()),
                Expr::val(to_micros(file.created_at)),
            ])
            .map_err(|_| StoreError::Corrupt("a file"))?;
        transaction.execute(&insert).await?;
        Ok(true)
    }

    async fn insert_attachment(
        transaction: &mut Transaction,
        attachment: &Attachment,
    ) -> Result<(), StoreError> {
        let mut insert = Query::insert();
        insert
            .into_table(AttachmentRow::Table)
            .columns([
                AttachmentRow::Id,
                AttachmentRow::Issue,
                AttachmentRow::Comment,
                AttachmentRow::File,
                AttachmentRow::Name,
                AttachmentRow::AddedBy,
                AttachmentRow::AddedAt,
                AttachmentRow::DeletedAt,
                AttachmentRow::Preview,
                AttachmentRow::Version,
            ])
            .values([
                Expr::val(attachment.id.stored()),
                Expr::val(attachment.issue.stored()),
                Expr::val(attachment.comment.map(StoredId::stored)),
                Expr::val(bytes_of(attachment.file)),
                Expr::val(attachment.name.as_str()),
                Expr::val(attachment.added_by.stored()),
                Expr::val(to_micros(attachment.added_at)),
                Expr::val(attachment.deleted_at.map(to_micros)),
                Expr::val(attachment.preview.code()),
                Expr::val(attachment.version),
            ])
            .map_err(|_| StoreError::Corrupt("an attachment"))?;
        transaction.execute(&insert).await.map(|_| ())
    }

    async fn set_attachment_deleted(
        transaction: &mut Transaction,
        id: AttachmentId,
        deleted_at: Option<Timestamp>,
    ) -> Result<bool, StoreError> {
        let mut update = Query::update();
        update
            .table(AttachmentRow::Table)
            .value(AttachmentRow::DeletedAt, deleted_at.map(to_micros))
            .value(
                AttachmentRow::Version,
                Expr::col(AttachmentRow::Version).add(1),
            )
            .and_where(Expr::col(AttachmentRow::Id).eq(id.stored()));
        // Only an attachment that is where the change expects it: not in the trash to put it
        // there, in the trash to take it out.
        update.and_where(if deleted_at.is_some() {
            Expr::col(AttachmentRow::DeletedAt).is_null()
        } else {
            Expr::col(AttachmentRow::DeletedAt).is_not_null()
        });
        Ok(transaction.execute(&update).await? > 0)
    }
}

/// Deletes the attachments that `doomed` finds (a select of their IDs), with the events of each,
/// which carry the file's name (ADR-0045, decision 4, M4-F93); the rows of the history made from
/// them stay, because they hold no name. The files go later, when nothing points to them. Says how
/// many attachments went.
pub(crate) async fn delete_attachments(
    transaction: &mut Transaction,
    doomed: &SelectStatement,
) -> Result<u64, StoreError> {
    forget_events(
        transaction,
        &events_about(RecordKind::Attachment, doomed.clone()),
    )
    .await?;
    let mut delete = Query::delete();
    delete
        .from_table(AttachmentRow::Table)
        .and_where(Expr::col(AttachmentRow::Id).in_subquery(doomed.clone()));
    transaction.execute(&delete).await
}

#[cfg(test)]
#[path = "tests/files.rs"]
mod tests;
