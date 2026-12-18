//! The files of an installation (ADR-0032 §1, ADR-0052 decision 8): the one implementation of the
//! port `FileStore`, on either set of [`Objects`] (the data folder or S3-compatible storage).
//!
//! What happens on the server's own disk is the same for both, in the `files/` folder of the data
//! folder:
//!
//! - `uploads/<upload>`: a file on its way, put together by appending the parts; the finished file
//!   is written to the objects once, by its hash;
//! - `previews/work/`: where the child writes a preview before the server accepts it, and where a
//!   file of S3-compatible storage is copied for the child to read or on its way to another store.
//!
//! No name here comes from a person: the folders hold IDs and hashes only.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use bb_app::backups::{DiskRoom, FilesRoom, StoredFileCopies};
use bb_app::context::SystemIds;
use bb_app::files::{ChunkReader, FileBody, FileHold, FileStore, Inspected, PartError, Sniffed};
use bb_app::ports::BoxFuture;
use bb_core::files::{
    FileStoreKind, LinkTarget, PreviewKind, PreviewStatus, TextKind, leaves_room,
};
use bb_core::hex;
use bb_core::id::{IdSource as _, UploadId};
use bb_core::security_log::Digest;
use sha2::{Digest as _, Sha256};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use crate::checked::{CheckedReader, ReadFailures, other_bytes};
use crate::objects::{
    FolderObjects, Objects, PREVIEWS, StorePlace, content_key, is_known_key, preview_key,
};
use crate::preview::{self, PreviewCommand, PreviewOutcome};
use crate::sniff::{HEAD_BYTES, sniff};

const UPLOADS: &str = "uploads";
const WORK: &str = "work";
const PREVIEW_EXTENSION: &str = "png";
const COPY_EXTENSION: &str = "copy";
/// The folder of the small object that *Check now* writes, reads and deletes.
const CHECK: &str = "check";
/// What that object holds.
const CHECK_BYTES: &[u8] = b"Bugaboo checks its file storage.";

/// How many random bytes name one attempt at a preview or a copy in the work folder.
const ATTEMPT_NAME_BYTES: usize = 8;

/// How many locks hold files apart: a hash is told by its first byte.
const HOLDS: usize = 256;

/// How many sizes of previews a backup asks the store for at a time
/// ([`StoredFiles::room_of`]): enough to hide the time a request to S3-compatible storage takes,
/// few enough not to flood it.
pub(crate) const PREVIEW_SIZES_AT_ONCE: usize = 32;

/// How many bytes a piece of a file holds when it is read.
const CHUNK_BYTES: usize = 64 * 1024;

/// What became of one file that was copied to another store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copied {
    /// Copied and read back with the bytes it is named by.
    Copied,
    /// The other store had it already.
    There,
    /// This store does not have it.
    Missing,
}

/// The files of an installation.
pub struct StoredFiles {
    /// The `files/` folder of the data folder: the uploads and the work folder.
    root: PathBuf,
    objects: Box<dyn Objects>,
    command: PreviewCommand,
    /// One lock for each upload that gets parts, so two parts of one upload are put one after the
    /// other.
    locks: Mutex<HashMap<UploadId, Arc<tokio::sync::Mutex<()>>>>,
    /// The locks of [`FileStore::hold`]: one for each first byte of a hash, so there are never
    /// more than [`HOLDS`] of them and files with the same first byte only wait for each other
    /// for the moment a clean-up or a finished upload takes.
    holds: Vec<Arc<tokio::sync::Mutex<()>>>,
    failures: Arc<ReadFailures>,
}

impl StoredFiles {
    /// The files in `root` (the `files/` folder of the data folder); previews are made by
    /// `command`.
    #[must_use]
    pub fn on_disk(root: impl Into<PathBuf>, command: PreviewCommand) -> Self {
        let root = root.into();
        Self::with_objects(root.clone(), Box::new(FolderObjects::new(root)), command)
    }

    pub(crate) fn with_objects(
        root: PathBuf,
        objects: Box<dyn Objects>,
        command: PreviewCommand,
    ) -> Self {
        Self {
            root,
            objects,
            command,
            locks: Mutex::default(),
            holds: (0..HOLDS).map(|_| Arc::default()).collect(),
            failures: Arc::default(),
        }
    }

    /// Where the finished files lie.
    #[must_use]
    pub fn place(&self) -> StorePlace {
        self.objects.place()
    }

    /// How many files were read back with other bytes since the server started (status page).
    #[must_use]
    pub fn read_failures(&self) -> u64 {
        self.failures.count()
    }

    /// *Check now* (ADR-0052, decision 10): writes, reads and deletes a small object.
    ///
    /// # Errors
    ///
    /// The error of the store, or other bytes read back.
    pub async fn check(&self) -> io::Result<()> {
        let key = format!("{CHECK}/{}", attempt_name());
        let local = self.work_file(CHECK, COPY_EXTENSION).await?;
        tokio::fs::write(&local, CHECK_BYTES).await?;
        let result = async {
            self.objects.put_file(&key, &local).await?;
            let body = self.objects.open(&key).await?.ok_or_else(other_bytes)?;
            if read_all(body.reader).await? == CHECK_BYTES {
                Ok(())
            } else {
                Err(other_bytes())
            }
        }
        .await;
        let _ = remove(&local).await;
        let deleted = self.objects.delete(&key).await;
        result.and(deleted)
    }

    /// Copies a stored file and its preview into `to` (`bugaboo files move`, ADR-0052 decision
    /// 11): the file is checked against its hash as it is read and again as it is read back from
    /// `to`. What `to` has already is left as it is; nothing is deleted here.
    ///
    /// # Errors
    ///
    /// The error of either store, or a file read with other bytes.
    pub async fn copy_into(&self, to: &Self, hash: Digest) -> io::Result<Copied> {
        let content = content_key(&hash);
        let outcome = if to.objects.size(&content).await?.is_some() {
            Copied::There
        } else if let Some(body) = self.open(hash, LinkTarget::File).await? {
            to.put_from(&content, body).await?;
            let back = to
                .open(hash, LinkTarget::File)
                .await?
                .ok_or_else(other_bytes)?;
            drain(back.reader).await?;
            Copied::Copied
        } else {
            return Ok(Copied::Missing);
        };
        let preview = preview_key(&hash);
        if to.objects.size(&preview).await?.is_none()
            && let Some(body) = self.objects.open(&preview).await?
        {
            to.put_from(&preview, body).await?;
        }
        Ok(outcome)
    }

    /// The stored file and its preview as files on this computer, by their keys, for a backup
    /// (ADR-0046, ADR-0052 decision 12): the files themselves when they lie on this computer, else
    /// copies in `work`, the file checked against its hash. What is not there is left out.
    ///
    async fn fetch_copies(&self, hash: Digest, work: &Path) -> io::Result<Vec<(String, PathBuf)>> {
        let mut found = Vec::new();
        for (key, target) in [
            (content_key(&hash), LinkTarget::File),
            (preview_key(&hash), LinkTarget::Preview),
        ] {
            if let Some(path) = self.objects.local_path(&key) {
                if tokio::fs::metadata(&path).await.is_ok() {
                    found.push((key, path));
                }
                continue;
            }
            if let Some(body) = self.open(hash, target).await? {
                let path = key
                    .split('/')
                    .fold(work.to_path_buf(), |path, part| path.join(part));
                create_parent(&path).await?;
                write_file(body.reader, &path).await?;
                found.push((key, path));
            }
        }
        Ok(found)
    }

    /// What the files with these hashes take in a backup beyond their sizes (ADR-0046): the sizes
    /// of their previews, asked [`PREVIEW_SIZES_AT_ONCE`] at a time, and whether
    /// [`Self::fetch_copies`] uses them where they lie. A preview whose size is not answered counts
    /// as the biggest preview there can be ([`preview::MAX_OUTPUT_BYTES`]), so a lost request never
    /// stops the backup here.
    async fn room_of(&self, hashes: &[Digest]) -> io::Result<FilesRoom> {
        use futures_util::StreamExt as _;
        let keys: Vec<String> = hashes.iter().map(preview_key).collect();
        let asked: Vec<_> = keys.iter().map(|key| self.objects.size(key)).collect();
        let answers: Vec<io::Result<Option<u64>>> = futures_util::stream::iter(asked)
            .buffer_unordered(PREVIEW_SIZES_AT_ONCE)
            .collect()
            .await;
        let previews = answers.into_iter().fold(0_u64, |previews, answer| {
            // Not answered: as big as a preview can be, so the room is never too small.
            let size = answer.map_or(preview::MAX_OUTPUT_BYTES, Option::unwrap_or_default);
            previews.saturating_add(size)
        });
        let in_place = hashes
            .iter()
            .all(|hash| self.objects.local_path(&content_key(hash)).is_some());
        Ok(FilesRoom { previews, in_place })
    }

    /// Puts a file of a backup back under its key (a restore, ADR-0052 decision 12); an object
    /// that is there already is the same file (it is named by its content) and stays. The file at
    /// `local` may be gone afterwards. A key that names no stored file or preview is refused.
    ///
    async fn put_back_copy(&self, key: &str, local: &Path) -> io::Result<()> {
        if !is_known_key(key) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a file of the backup is not a stored file",
            ));
        }
        if self.objects.size(key).await?.is_some() {
            return Ok(());
        }
        self.objects.put_file(key, local).await
    }

    /// Writes what `body` holds as the object `key`, through a file in the work folder.
    async fn put_from(&self, key: &str, body: FileBody) -> io::Result<()> {
        let local = self
            .work_file(&key.replace('/', "-"), COPY_EXTENSION)
            .await?;
        let written = async {
            write_file(body.reader, &local).await?;
            self.objects.put_file(key, &local).await
        }
        .await;
        if written.is_err() {
            let _ = remove(&local).await;
        }
        written
    }

    /// A new file name in the work folder, with a name of its own for each attempt (two attempts
    /// at the same file, a job taken again after its lease ran out, never write into each other's
    /// work file), its folder made.
    async fn work_file(&self, name: &str, extension: &str) -> io::Result<PathBuf> {
        Ok(self
            .work_folder()
            .await?
            .join(format!("{name}-{}.{extension}", attempt_name())))
    }

    /// The folder where previews are made and children work, made if it is not there.
    async fn work_folder(&self) -> io::Result<PathBuf> {
        let folder = self.root.join(PREVIEWS).join(WORK);
        tokio::fs::create_dir_all(&folder).await?;
        Ok(folder)
    }

    fn upload_path(&self, upload: UploadId) -> PathBuf {
        self.root.join(UPLOADS).join(upload.to_string())
    }

    fn lock_of(&self, upload: UploadId) -> Arc<tokio::sync::Mutex<()>> {
        let mut locks = self.locks.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(locks.entry(upload).or_default())
    }

    fn forget_lock(&self, upload: UploadId) {
        self.locks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&upload);
    }

    /// The stored file as a file on this computer that the child of a preview may read: the file
    /// itself, or a checked copy in the work folder (`true`: delete it afterwards).
    async fn readable_copy(&self, hash: Digest) -> io::Result<Option<(PathBuf, bool)>> {
        if let Some(path) = self.objects.local_path(&content_key(&hash)) {
            return Ok(tokio::fs::metadata(&path)
                .await
                .is_ok()
                .then_some((path, false)));
        }
        let Some(body) = self.open(hash, LinkTarget::File).await? else {
            return Ok(None);
        };
        let copy = self
            .work_file(&hex::encode(hash.as_bytes()), COPY_EXTENSION)
            .await?;
        if let Err(error) = write_file(body.reader, &copy).await {
            let _ = remove(&copy).await;
            return Err(error);
        }
        Ok(Some((copy, true)))
    }
}

fn attempt_name() -> String {
    hex::encode(&SystemIds.random()[..ATTEMPT_NAME_BYTES])
}

/// Makes the folder that holds `path`.
pub(crate) async fn create_parent(path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(parent) => tokio::fs::create_dir_all(parent).await,
        None => Ok(()),
    }
}

/// Removes a file; a file that is not there is no error.
pub(crate) async fn remove(path: &Path) -> io::Result<()> {
    match tokio::fs::remove_file(path).await {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Writes every piece of `reader` into a new file at `path`.
async fn write_file(mut reader: Box<dyn ChunkReader>, path: &Path) -> io::Result<()> {
    let mut file = tokio::fs::File::create(path).await?;
    while let Some(piece) = reader.next_chunk().await? {
        file.write_all(&piece).await?;
    }
    file.sync_all().await
}

/// Reads every piece of `reader` and throws them away: what the check of a copy needs.
async fn drain(mut reader: Box<dyn ChunkReader>) -> io::Result<()> {
    while reader.next_chunk().await?.is_some() {}
    Ok(())
}

/// Every piece of `reader`, one after the other. Only for small objects.
async fn read_all(mut reader: Box<dyn ChunkReader>) -> io::Result<Vec<u8>> {
    let mut all = Vec::new();
    while let Some(piece) = reader.next_chunk().await? {
        all.extend(piece);
    }
    Ok(all)
}

/// The hash, the size and the first bytes of the file at `path`, read in pieces.
fn read_through(path: &Path) -> io::Result<(Digest, u64, Vec<u8>)> {
    use std::io::Read as _;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut head = Vec::with_capacity(HEAD_BYTES);
    let mut buffer = vec![0_u8; CHUNK_BYTES];
    let mut size = 0_u64;
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        let piece = &buffer[..read];
        hasher.update(piece);
        size += read as u64;
        if head.len() < HEAD_BYTES {
            let room = HEAD_BYTES - head.len();
            head.extend_from_slice(&piece[..piece.len().min(room)]);
        }
    }
    Ok((Digest::new(hasher.finalize().into()), size, head))
}

pub(crate) struct DiskReader(pub(crate) tokio::fs::File);

impl ChunkReader for DiskReader {
    fn next_chunk(&mut self) -> BoxFuture<'_, io::Result<Option<Vec<u8>>>> {
        Box::pin(async move {
            let mut buffer = vec![0_u8; CHUNK_BYTES];
            let read = self.0.read(&mut buffer).await?;
            buffer.truncate(read);
            Ok((read > 0).then_some(buffer))
        })
    }
}

/// The stored files as a backup reads them and a restore writes them, wherever they lie (ADR-0046,
/// ADR-0052 decision 12).
impl StoredFileCopies for StoredFiles {
    fn fetch<'a>(
        &'a self,
        hash: Digest,
        work: &'a Path,
    ) -> BoxFuture<'a, io::Result<Vec<(String, PathBuf)>>> {
        Box::pin(self.fetch_copies(hash, work))
    }

    fn room<'a>(&'a self, hashes: &'a [Digest]) -> BoxFuture<'a, io::Result<FilesRoom>> {
        Box::pin(self.room_of(hashes))
    }

    fn put_back<'a>(&'a self, path: &'a str, local: &'a Path) -> BoxFuture<'a, io::Result<()>> {
        Box::pin(self.put_back_copy(path, local))
    }
}

/// How many bytes are free on the disk of `folder`, which must be there: for the room an upload
/// or a backup needs ([`leaves_room`]).
///
/// # Errors
/// When the system cannot tell.
pub fn free_room(folder: &Path) -> io::Result<u64> {
    fs4::available_space(folder)
}

/// How many bytes are free on the disks of the work folder of a backup and of the folder of the
/// backups, which must both be there, and whether they are one disk: then a backup needs room for
/// its copies and its archive on it together ([`bb_app::backups::BackupSize::refusal`]).
///
/// # Errors
/// When the system cannot tell.
pub fn backup_room(work: &Path, folder: &Path) -> io::Result<DiskRoom> {
    Ok(DiskRoom {
        work: free_room(work)?,
        folder: free_room(folder)?,
        one_disk: one_disk(work, folder)?,
    })
}

/// Whether two folders that are there lie on one device.
#[cfg(unix)]
fn one_disk(first: &Path, second: &Path) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt as _;
    Ok(std::fs::metadata(first)?.dev() == std::fs::metadata(second)?.dev())
}

/// Whether two folders that are there lie on one volume: the drive or share their real paths
/// begin with. A volume mounted into a folder of another counts as that one, so its room is
/// counted once for both, which asks for more room, never for less.
#[cfg(windows)]
fn one_disk(first: &Path, second: &Path) -> io::Result<bool> {
    let volume = |path: &Path| -> io::Result<String> {
        Ok(path
            .canonicalize()?
            .components()
            .next()
            .map(|start| start.as_os_str().to_string_lossy().to_lowercase())
            .unwrap_or_default())
    };
    Ok(volume(first)? == volume(second)?)
}

impl FileStore for StoredFiles {
    fn sniff(&self, head: &[u8]) -> Sniffed {
        sniff(head)
    }

    fn hold(&self, hash: Digest) -> BoxFuture<'_, FileHold> {
        let lock = Arc::clone(&self.holds[usize::from(hash.as_bytes()[0])]);
        Box::pin(async move { Box::new(lock.lock_owned().await) as FileHold })
    }

    fn has_room(&self, bytes: u64) -> BoxFuture<'_, io::Result<bool>> {
        Box::pin(async move {
            tokio::fs::create_dir_all(&self.root).await?;
            let root = self.root.clone();
            let free = tokio::task::spawn_blocking(move || free_room(&root))
                .await
                .map_err(io::Error::other)??;
            Ok(leaves_room(free, bytes))
        })
    }

    fn begin_upload(&self, upload: UploadId) -> BoxFuture<'_, io::Result<()>> {
        Box::pin(async move {
            let path = self.upload_path(upload);
            create_parent(&path).await?;
            tokio::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .await
                .map(|_| ())
        })
    }

    fn received(&self, upload: UploadId) -> BoxFuture<'_, io::Result<u64>> {
        Box::pin(async move {
            match tokio::fs::metadata(self.upload_path(upload)).await {
                Ok(metadata) => Ok(metadata.len()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(0),
                Err(error) => Err(error),
            }
        })
    }

    fn write_part(
        &self,
        upload: UploadId,
        offset: u64,
        bytes: Vec<u8>,
    ) -> BoxFuture<'_, Result<u64, PartError>> {
        Box::pin(async move {
            let lock = self.lock_of(upload);
            let _turn = lock.lock().await;
            let mut file = tokio::fs::OpenOptions::new()
                .append(true)
                .open(self.upload_path(upload))
                .await?;
            let length = file.metadata().await?.len();
            if length != offset {
                return Err(PartError::OutOfOrder { received: length });
            }
            file.write_all(&bytes).await?;
            // The part is on disk before the client is told, so a crash never leaves the client
            // ahead of the server.
            file.sync_data().await?;
            Ok(length + bytes.len() as u64)
        })
    }

    fn inspect_upload(&self, upload: UploadId) -> BoxFuture<'_, io::Result<Inspected>> {
        Box::pin(async move {
            let path = self.upload_path(upload);
            let (hash, size, head) = tokio::task::spawn_blocking(move || read_through(&path))
                .await
                .map_err(io::Error::other)??;
            Ok(Inspected {
                hash,
                size,
                sniffed: sniff(&head),
            })
        })
    }

    fn keep_upload(&self, upload: UploadId, hash: Digest) -> BoxFuture<'_, io::Result<()>> {
        Box::pin(async move {
            let from = self.upload_path(upload);
            let key = content_key(&hash);
            let size = tokio::fs::metadata(&from).await?.len();
            if self.objects.size(&key).await? == Some(size) {
                // The same content is stored already: a file is stored once.
                remove(&from).await?;
            } else {
                // Not there, or not whole (a copy that was cut short): put this one in its place.
                self.objects.put_file(&key, &from).await?;
            }
            self.forget_lock(upload);
            Ok(())
        })
    }

    fn discard_upload(&self, upload: UploadId) -> BoxFuture<'_, io::Result<()>> {
        Box::pin(async move {
            self.forget_lock(upload);
            remove(&self.upload_path(upload)).await
        })
    }

    fn open(
        &self,
        hash: Digest,
        target: LinkTarget,
    ) -> BoxFuture<'_, io::Result<Option<FileBody>>> {
        Box::pin(async move {
            Ok(match target {
                LinkTarget::File => {
                    self.objects
                        .open(&content_key(&hash))
                        .await?
                        .map(|body| FileBody {
                            size: body.size,
                            reader: Box::new(CheckedReader::new(
                                body.reader,
                                hash,
                                body.size,
                                Arc::clone(&self.failures),
                            )),
                        })
                }
                // A preview is made by the server itself from the checked file; it has no hash of
                // its own to check.
                LinkTarget::Preview => self.objects.open(&preview_key(&hash)).await?,
            })
        })
    }

    fn create_preview(
        &self,
        hash: Digest,
        kind: PreviewKind,
    ) -> BoxFuture<'_, io::Result<PreviewStatus>> {
        Box::pin(async move {
            let Some((input, copied)) = self.readable_copy(hash).await? else {
                return Ok(PreviewStatus::Without);
            };
            let made = match self
                .work_file(&hex::encode(hash.as_bytes()), PREVIEW_EXTENSION)
                .await
            {
                Ok(work) => preview::create(&self.command, kind, &input, &work)
                    .await
                    .map(|outcome| (outcome, work)),
                Err(error) => Err(error),
            };
            if copied {
                remove(&input).await?;
            }
            let (outcome, work) = made?;
            if outcome != PreviewOutcome::Created {
                tracing::info!(?outcome, kind = kind.code(), "a file got no preview");
                return Ok(PreviewStatus::Without);
            }
            // Only the move into place is held: the clean-up holds the file while it deletes, so a
            // preview of a file that went meanwhile is thrown away instead of left behind.
            let _hold = self.hold(hash).await;
            if self.objects.size(&content_key(&hash)).await?.is_none() {
                remove(&work).await?;
                return Ok(PreviewStatus::Without);
            }
            self.objects.put_file(&preview_key(&hash), &work).await?;
            Ok(PreviewStatus::Ready)
        })
    }

    fn read_text(&self, hash: Digest, kind: TextKind) -> BoxFuture<'_, io::Result<Option<String>>> {
        Box::pin(async move {
            let Some((input, copied)) = self.readable_copy(hash).await? else {
                return Ok(None);
            };
            // The child works in the folder of the previews, as a preview does, and writes nothing.
            let read = match self.work_folder().await {
                Ok(folder) => preview::read_text(&self.command, kind, &input, &folder).await,
                Err(error) => Err(error),
            };
            if copied {
                remove(&input).await?;
            }
            let (outcome, text) = read?;
            if text.is_none() {
                tracing::info!(?outcome, kind = kind.code(), "a file gave no text");
            }
            Ok(text)
        })
    }

    fn delete(&self, hash: Digest) -> BoxFuture<'_, io::Result<()>> {
        Box::pin(async move {
            self.objects.delete(&content_key(&hash)).await?;
            self.objects.delete(&preview_key(&hash)).await
        })
    }

    fn store_kind(&self) -> FileStoreKind {
        self.place().kind()
    }

    fn check_store(&self) -> BoxFuture<'_, io::Result<()>> {
        Box::pin(self.check())
    }
}

#[cfg(test)]
#[path = "stored/tests.rs"]
mod tests;
