//! The objects in S3-compatible storage (ATT-06, ADR-0052 decision 8), on the library
//! `object_store`: the files and previews of an installation as objects of one bucket, under a
//! prefix. Uploads, holds, previews and the check of every read are the ones of
//! [`StoredFiles`](crate::StoredFiles); this is only where the finished objects lie.
//!
//! An object is written in one request up to [`PART_BYTES`], in parts above it; it is read in
//! ranges of [`RANGE_BYTES`], so a big file never sits in memory as a whole. No redirect is
//! followed, so a signed request never goes to another address. The address of the store never
//! leaves the server: a browser gets a file through Bugaboo's signed links only.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use bb_app::files::{ChunkReader, FileBody};
use bb_app::ports::BoxFuture;
use object_store::aws::{AmazonS3, AmazonS3Builder};
use object_store::path::Path as ObjectPath;
use object_store::{ClientOptions, ObjectStoreExt as _, PutPayload, RetryConfig, WriteMultipart};
use tokio::io::AsyncReadExt as _;
use zeroize::Zeroizing;

use crate::objects::{Objects, StorePlace};
use crate::preview::PreviewCommand;
use crate::stored::{StoredFiles, remove};

/// The size up to which an object is written in one request, and the size of each part above it
/// (S3 asks for parts of at least 5 MiB).
pub(crate) const PART_BYTES: usize = 8 * 1024 * 1024;

/// How many bytes one request reads of an object.
const RANGE_BYTES: u64 = 1024 * 1024;

/// How many parts of one object are on their way at once.
const PARTS_AT_ONCE: usize = 2;

/// How often a request that failed on the way is tried again, and for how long at most.
const RETRIES: usize = 3;
const RETRY_TIME: Duration = Duration::from_secs(30);

/// How long a connection may take to open, and a whole request (a part at most).
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_mins(2);

/// The settings of S3-compatible storage (ADR-0052, decision 10): start-up settings, and the
/// secret, which is kept encrypted with the master key and never shown.
#[derive(Clone)]
pub struct S3Settings {
    /// The address of the storage, `https://…` (or `http://…` for one the administrator chose so).
    pub address: String,
    /// The bucket.
    pub bucket: String,
    /// The region the storage asks for in its signatures.
    pub region: String,
    /// The prefix of every key, empty for none.
    pub prefix: String,
    /// The ID of the access key.
    pub key_id: String,
    /// The secret of the access key.
    pub secret: Zeroizing<String>,
}

impl std::fmt::Debug for S3Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("S3Settings")
            .field("address", &self.address)
            .field("bucket", &self.bucket)
            .field("region", &self.region)
            .field("prefix", &self.prefix)
            .finish_non_exhaustive()
    }
}

impl StoredFiles {
    /// The files in S3-compatible storage; uploads are put together and previews made in `root`
    /// (the `files/` folder of the data folder), previews by `command`.
    ///
    /// # Errors
    ///
    /// Settings that the library refuses (an address that is not one).
    pub fn in_s3(
        root: impl Into<PathBuf>,
        settings: &S3Settings,
        command: PreviewCommand,
    ) -> io::Result<Self> {
        Ok(Self::with_objects(
            root.into(),
            Box::new(S3Objects::new(settings)?),
            command,
        ))
    }
}

/// The objects of one bucket under one prefix.
struct S3Objects {
    store: Arc<AmazonS3>,
    prefix: String,
    place: StorePlace,
}

impl S3Objects {
    fn new(settings: &S3Settings) -> io::Result<Self> {
        let store = AmazonS3Builder::new()
            .with_endpoint(&settings.address)
            .with_bucket_name(&settings.bucket)
            .with_region(&settings.region)
            .with_access_key_id(&settings.key_id)
            .with_secret_access_key(settings.secret.as_str())
            .with_virtual_hosted_style_request(false)
            .with_retry(RetryConfig {
                max_retries: RETRIES,
                retry_timeout: RETRY_TIME,
                ..RetryConfig::default()
            })
            .with_client_options(
                ClientOptions::new()
                    .with_allow_http(settings.address.starts_with("http://"))
                    .with_connect_timeout(CONNECT_TIMEOUT)
                    .with_timeout(REQUEST_TIMEOUT),
            )
            .build()
            .map_err(store_error)?;
        let prefix = settings.prefix.trim_matches('/').to_owned();
        Ok(Self {
            store: Arc::new(store),
            place: StorePlace::S3 {
                address: settings.address.clone(),
                bucket: settings.bucket.clone(),
                prefix: prefix.clone(),
            },
            prefix,
        })
    }

    fn path(&self, key: &str) -> ObjectPath {
        if self.prefix.is_empty() {
            ObjectPath::from(key)
        } else {
            ObjectPath::from(format!("{}/{key}", self.prefix))
        }
    }

    async fn put_parts(&self, path: &ObjectPath, mut file: tokio::fs::File) -> io::Result<()> {
        let upload = self.store.put_multipart(path).await.map_err(store_error)?;
        let mut writer = WriteMultipart::new_with_chunk_size(upload, PART_BYTES);
        let mut buffer = vec![0_u8; PART_BYTES];
        let written = async {
            loop {
                let read = file.read(&mut buffer).await?;
                if read == 0 {
                    return Ok(());
                }
                writer
                    .wait_for_capacity(PARTS_AT_ONCE)
                    .await
                    .map_err(store_error)?;
                writer.write(&buffer[..read]);
            }
        }
        .await;
        match written {
            Ok(()) => writer.finish().await.map(|_| ()).map_err(store_error),
            Err(error) => {
                let _ = writer.abort().await;
                Err(error)
            }
        }
    }
}

/// An error of the library as an error of the store; a missing object is `NotFound`. The text
/// names the object and the kind of failure, never a key.
fn store_error(error: object_store::Error) -> io::Error {
    match error {
        object_store::Error::NotFound { .. } => io::Error::from(io::ErrorKind::NotFound),
        other => io::Error::other(other),
    }
}

/// `None` for an object that is not there.
fn found<T>(result: object_store::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(object_store::Error::NotFound { .. }) => Ok(None),
        Err(error) => Err(store_error(error)),
    }
}

impl Objects for S3Objects {
    fn size<'a>(&'a self, key: &'a str) -> BoxFuture<'a, io::Result<Option<u64>>> {
        Box::pin(
            async move { Ok(found(self.store.head(&self.path(key)).await)?.map(|meta| meta.size)) },
        )
    }

    fn put_file<'a>(&'a self, key: &'a str, from: &'a Path) -> BoxFuture<'a, io::Result<()>> {
        Box::pin(async move {
            let path = self.path(key);
            let size = tokio::fs::metadata(from).await?.len();
            if size <= PART_BYTES as u64 {
                let bytes = tokio::fs::read(from).await?;
                self.store
                    .put(&path, PutPayload::from(bytes))
                    .await
                    .map_err(store_error)?;
            } else {
                self.put_parts(&path, tokio::fs::File::open(from).await?)
                    .await?;
            }
            remove(from).await
        })
    }

    fn open<'a>(&'a self, key: &'a str) -> BoxFuture<'a, io::Result<Option<FileBody>>> {
        Box::pin(async move {
            let path = self.path(key);
            let Some(meta) = found(self.store.head(&path).await)? else {
                return Ok(None);
            };
            Ok(Some(FileBody {
                size: meta.size,
                reader: Box::new(RangeReader {
                    store: Arc::clone(&self.store),
                    path,
                    size: meta.size,
                    at: 0,
                }),
            }))
        })
    }

    fn local_path(&self, _key: &str) -> Option<PathBuf> {
        None
    }

    fn delete<'a>(&'a self, key: &'a str) -> BoxFuture<'a, io::Result<()>> {
        Box::pin(async move {
            found(self.store.delete(&self.path(key)).await)?;
            Ok(())
        })
    }

    fn place(&self) -> StorePlace {
        self.place.clone()
    }
}

/// Reads an object range by range.
struct RangeReader {
    store: Arc<AmazonS3>,
    path: ObjectPath,
    size: u64,
    at: u64,
}

impl ChunkReader for RangeReader {
    fn next_chunk(&mut self) -> BoxFuture<'_, io::Result<Option<Vec<u8>>>> {
        Box::pin(async move {
            if self.at >= self.size {
                return Ok(None);
            }
            let end = self.size.min(self.at + RANGE_BYTES);
            let bytes = self
                .store
                .get_range(&self.path, self.at..end)
                .await
                .map_err(store_error)?;
            if bytes.is_empty() {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
            }
            self.at += bytes.len() as u64;
            Ok(Some(bytes.to_vec()))
        })
    }
}
