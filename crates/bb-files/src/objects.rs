//! Where the finished files and their previews lie (ADR-0032 §1, ADR-0052 decision 8): the
//! `files/` folder of the data folder, or a bucket of S3-compatible storage. Both are a set of
//! objects named by keys; the uploads, the holds, the previews and the check of every read sit on
//! top of them once, in [`StoredFiles`](crate::StoredFiles).
//!
//! - `content/<aa>/<hash>`: a finished file, named by the SHA-256 of its content (`aa` is the first
//!   byte, so no folder holds millions of files);
//! - `previews/<aa>/<hash>.png`: the preview of a file.
//!
//! No key comes from a person: the keys hold hashes only.

use std::io;
use std::path::{Path, PathBuf};

use bb_app::files::FileBody;
use bb_app::ports::BoxFuture;
use bb_core::files::FileStoreKind;
use bb_core::hex;
use bb_core::security_log::Digest;

use crate::stored::{DiskReader, create_parent, remove};

pub(crate) const CONTENT: &str = "content";
pub(crate) const PREVIEWS: &str = "previews";
const PREVIEW_EXTENSION: &str = "png";

/// The key of a stored file.
pub(crate) fn content_key(hash: &Digest) -> String {
    let name = hex::encode(hash.as_bytes());
    format!("{CONTENT}/{}/{name}", &name[..2])
}

/// The key of the preview of a stored file.
pub(crate) fn preview_key(hash: &Digest) -> String {
    let name = hex::encode(hash.as_bytes());
    format!("{PREVIEWS}/{}/{name}.{PREVIEW_EXTENSION}", &name[..2])
}

/// Whether `key` is the key of a stored file or of a preview, as [`content_key`] and
/// [`preview_key`] write them: what a restore accepts from a backup.
pub(crate) fn is_known_key(key: &str) -> bool {
    let name = |text: &str| {
        text.len() == 2 * Digest::LENGTH
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    };
    let mut parts = key.split('/');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(CONTENT), Some(folder), Some(file), None) => {
            name(file) && file.starts_with(folder) && folder.len() == 2
        }
        (Some(PREVIEWS), Some(folder), Some(file), None) => file
            .strip_suffix(&format!(".{PREVIEW_EXTENSION}"))
            .is_some_and(|file| name(file) && file.starts_with(folder) && folder.len() == 2),
        _ => false,
    }
}

/// Where the files of an installation lie, as the status page and the mark of a move name it. It
/// holds no secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StorePlace {
    /// The `files/` folder of the data folder.
    ThisComputer,
    /// A bucket of S3-compatible storage.
    S3 {
        /// The address of the storage.
        address: String,
        /// The bucket.
        bucket: String,
        /// The prefix of every key, empty for none.
        prefix: String,
    },
}

impl StorePlace {
    /// The kind of store, as the setting `files_store` names it.
    #[must_use]
    pub fn kind(&self) -> FileStoreKind {
        match self {
            Self::ThisComputer => FileStoreKind::ThisComputer,
            Self::S3 { .. } => FileStoreKind::S3,
        }
    }

    /// One line that names the place, for the mark of a move: the same place gives the same line.
    #[must_use]
    pub fn mark(&self) -> String {
        match self {
            Self::ThisComputer => FileStoreKind::ThisComputer.code().to_owned(),
            Self::S3 {
                address,
                bucket,
                prefix,
            } => format!("{} {address} {bucket} {prefix}", FileStoreKind::S3.code()),
        }
    }
}

/// A set of objects named by keys.
pub(crate) trait Objects: Send + Sync {
    /// The size of the object, or `None` when it is not there.
    fn size<'a>(&'a self, key: &'a str) -> BoxFuture<'a, io::Result<Option<u64>>>;

    /// Writes the file at `from` as the object `key`, in place of one that is there. The file at
    /// `from` is gone afterwards.
    fn put_file<'a>(&'a self, key: &'a str, from: &'a Path) -> BoxFuture<'a, io::Result<()>>;

    /// Reads the object, or `None` when it is not there.
    fn open<'a>(&'a self, key: &'a str) -> BoxFuture<'a, io::Result<Option<FileBody>>>;

    /// The object as a file on this computer that a program may read, when the objects are files
    /// on this computer.
    fn local_path(&self, key: &str) -> Option<PathBuf>;

    /// Deletes the object; one that is not there is no error.
    fn delete<'a>(&'a self, key: &'a str) -> BoxFuture<'a, io::Result<()>>;

    /// Where the objects lie.
    fn place(&self) -> StorePlace;
}

/// The objects as files in a folder of this computer, a key's parts as folders.
pub(crate) struct FolderObjects {
    root: PathBuf,
}

impl FolderObjects {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn path(&self, key: &str) -> PathBuf {
        key.split('/')
            .fold(self.root.clone(), |path, part| path.join(part))
    }
}

impl Objects for FolderObjects {
    fn size<'a>(&'a self, key: &'a str) -> BoxFuture<'a, io::Result<Option<u64>>> {
        Box::pin(async move {
            match tokio::fs::metadata(self.path(key)).await {
                Ok(metadata) => Ok(Some(metadata.len())),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(error),
            }
        })
    }

    fn put_file<'a>(&'a self, key: &'a str, from: &'a Path) -> BoxFuture<'a, io::Result<()>> {
        Box::pin(async move {
            let to = self.path(key);
            create_parent(&to).await?;
            remove(&to).await?;
            if tokio::fs::rename(from, &to).await.is_err() {
                // Another disk (the work folder of a restore): copied, then removed.
                tokio::fs::copy(from, &to).await?;
                remove(from).await?;
            }
            Ok(())
        })
    }

    fn open<'a>(&'a self, key: &'a str) -> BoxFuture<'a, io::Result<Option<FileBody>>> {
        Box::pin(async move {
            let file = match tokio::fs::File::open(self.path(key)).await {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(error),
            };
            let size = file.metadata().await?.len();
            Ok(Some(FileBody {
                size,
                reader: Box::new(DiskReader(file)),
            }))
        })
    }

    fn local_path(&self, key: &str) -> Option<PathBuf> {
        Some(self.path(key))
    }

    fn delete<'a>(&'a self, key: &'a str) -> BoxFuture<'a, io::Result<()>> {
        Box::pin(async move { remove(&self.path(key)).await })
    }

    fn place(&self) -> StorePlace {
        StorePlace::ThisComputer
    }
}
