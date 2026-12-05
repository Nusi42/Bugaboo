//! The objects in S3-compatible storage (ATT-06; ADR-0052 decision 8, as amended on 2026-12-05):
//! the files and previews of an installation as objects of one bucket, under a prefix. Uploads,
//! holds, previews and the check of every read are the ones of
//! [`StoredFiles`](crate::StoredFiles); this is only where the finished objects lie.
//!
//! `rusty-s3` signs each request (an address signed for a short time) and reads the answers in
//! XML; it sends nothing itself. The requests go through `ureq` (`request.rs`). An object is written
//! in one request up to [`PART_BYTES`], in parts above it; it is read in ranges of [`RANGE_BYTES`],
//! so a big file never sits in memory as a whole. A signed address is made, used and forgotten on
//! the server: a browser gets a file through Bugaboo's signed links only.

mod request;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use bb_app::files::{ChunkReader, FileBody};
use bb_app::ports::BoxFuture;
use rusty_s3::actions::CreateMultipartUpload;
use rusty_s3::{Bucket, Credentials, Method, S3Action, UrlStyle};
use tokio::io::AsyncReadExt as _;
use url::Url;
use zeroize::Zeroizing;

use self::request::{Answer, Client};
use crate::objects::{Objects, StorePlace};
use crate::preview::PreviewCommand;
use crate::stored::{StoredFiles, remove};

/// The size up to which an object is written in one request, and the size of each part above it
/// (S3 asks for parts of at least 5 MiB).
pub(crate) const PART_BYTES: usize = 8 * 1024 * 1024;

/// How many bytes one request reads of an object.
const RANGE_BYTES: u64 = 1024 * 1024;

/// How long a signed address holds: long enough for one request, which has a shorter time limit
/// of its own.
const SIGNED_FOR: Duration = Duration::from_mins(5);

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
    /// An address that is not one, or a bucket name that cannot be part of it.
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
    bucket: Arc<Bucket>,
    credentials: Arc<Credentials>,
    client: Client,
    prefix: String,
    place: StorePlace,
}

fn invalid(what: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, what)
}

/// An answer that is a success, or the error of the store.
fn accepted(answer: Answer, method: Method) -> io::Result<Answer> {
    if answer.ok() {
        Ok(answer)
    } else {
        Err(answer.refused(method))
    }
}

impl S3Objects {
    fn new(settings: &S3Settings) -> io::Result<Self> {
        let address: Url = settings
            .address
            .parse()
            .map_err(|_| invalid("the address of the file storage is not an address"))?;
        let bucket = Bucket::new(
            address,
            UrlStyle::Path,
            settings.bucket.clone(),
            settings.region.clone(),
        )
        .map_err(|_| invalid("the address or the bucket of the file storage is not usable"))?;
        let prefix = settings.prefix.trim_matches('/').to_owned();
        Ok(Self {
            bucket: Arc::new(bucket),
            credentials: Arc::new(Credentials::new(
                settings.key_id.clone(),
                settings.secret.as_str(),
            )),
            client: Client::new(),
            place: StorePlace::S3 {
                address: settings.address.clone(),
                bucket: settings.bucket.clone(),
                prefix: prefix.clone(),
            },
            prefix,
        })
    }

    fn name(&self, key: &str) -> String {
        if self.prefix.is_empty() {
            key.to_owned()
        } else {
            format!("{}/{key}", self.prefix)
        }
    }

    /// Sends a request with `body` and no headers of its own.
    async fn send(&self, method: Method, url: Url, body: Vec<u8>) -> io::Result<Answer> {
        self.client.send(method, url, Vec::new(), body).await
    }

    /// The size of the object `name`, or `None` when it is not there.
    async fn head(&self, name: &str) -> io::Result<Option<u64>> {
        let url = self
            .bucket
            .head_object(Some(&self.credentials), name)
            .sign(SIGNED_FOR);
        let answer = self.send(Method::Head, url, Vec::new()).await?;
        if answer.status == 404 {
            return Ok(None);
        }
        Ok(Some(
            accepted(answer, Method::Head)?.length.unwrap_or_default(),
        ))
    }

    /// Writes the file in parts; an upload that fails half way is given up, so the store keeps no
    /// part of it.
    async fn put_parts(&self, name: &str, file: tokio::fs::File) -> io::Result<()> {
        let url = self
            .bucket
            .create_multipart_upload(Some(&self.credentials), name)
            .sign(SIGNED_FOR);
        let answer = accepted(
            self.send(Method::Post, url, Vec::new()).await?,
            Method::Post,
        )?;
        let started = CreateMultipartUpload::parse_response(&String::from_utf8_lossy(&answer.body))
            .map_err(|_| invalid("the file storage answered with something else"))?;
        let upload = started.upload_id();
        let finished = match self.put_each_part(name, upload, file).await {
            Ok(tags) => {
                let action = self.bucket.complete_multipart_upload(
                    Some(&self.credentials),
                    name,
                    upload,
                    tags.iter().map(String::as_str),
                );
                let url = action.sign(SIGNED_FOR);
                let body = action.body().into_bytes();
                self.send(Method::Post, url, body)
                    .await
                    .and_then(|answer| accepted(answer, Method::Post))
                    .map(|_| ())
            }
            Err(error) => Err(error),
        };
        if finished.is_err() {
            let url = self
                .bucket
                .abort_multipart_upload(Some(&self.credentials), name, upload)
                .sign(SIGNED_FOR);
            let _ = self.send(Method::Delete, url, Vec::new()).await;
        }
        finished
    }

    /// Sends the parts of `file` one after the other: the tag of each, in order.
    async fn put_each_part(
        &self,
        name: &str,
        upload: &str,
        mut file: tokio::fs::File,
    ) -> io::Result<Vec<String>> {
        let mut tags = Vec::new();
        loop {
            let mut part = Vec::with_capacity(PART_BYTES);
            (&mut file)
                .take(PART_BYTES as u64)
                .read_to_end(&mut part)
                .await?;
            if part.is_empty() {
                return Ok(tags);
            }
            let number = u16::try_from(tags.len() + 1)
                .map_err(|_| invalid("a file has too many parts for the file storage"))?;
            let url = self
                .bucket
                .upload_part(Some(&self.credentials), name, number, upload)
                .sign(SIGNED_FOR);
            let answer = accepted(self.send(Method::Put, url, part).await?, Method::Put)?;
            tags.push(
                answer
                    .etag
                    .ok_or_else(|| invalid("the file storage named no tag of a part"))?,
            );
        }
    }
}

impl Objects for S3Objects {
    fn size<'a>(&'a self, key: &'a str) -> BoxFuture<'a, io::Result<Option<u64>>> {
        Box::pin(async move { self.head(&self.name(key)).await })
    }

    fn put_file<'a>(&'a self, key: &'a str, from: &'a Path) -> BoxFuture<'a, io::Result<()>> {
        Box::pin(async move {
            let name = self.name(key);
            let size = tokio::fs::metadata(from).await?.len();
            if size <= PART_BYTES as u64 {
                let url = self
                    .bucket
                    .put_object(Some(&self.credentials), &name)
                    .sign(SIGNED_FOR);
                let bytes = tokio::fs::read(from).await?;
                accepted(self.send(Method::Put, url, bytes).await?, Method::Put)?;
            } else {
                self.put_parts(&name, tokio::fs::File::open(from).await?)
                    .await?;
            }
            remove(from).await
        })
    }

    fn open<'a>(&'a self, key: &'a str) -> BoxFuture<'a, io::Result<Option<FileBody>>> {
        Box::pin(async move {
            let name = self.name(key);
            let Some(size) = self.head(&name).await? else {
                return Ok(None);
            };
            Ok(Some(FileBody {
                size,
                reader: Box::new(RangeReader {
                    bucket: Arc::clone(&self.bucket),
                    credentials: Arc::clone(&self.credentials),
                    client: self.client.clone(),
                    name,
                    size,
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
            let url = self
                .bucket
                .delete_object(Some(&self.credentials), &self.name(key))
                .sign(SIGNED_FOR);
            let answer = self.send(Method::Delete, url, Vec::new()).await?;
            if answer.status == 404 {
                return Ok(());
            }
            accepted(answer, Method::Delete).map(|_| ())
        })
    }

    fn place(&self) -> StorePlace {
        self.place.clone()
    }
}

/// Reads an object range by range.
struct RangeReader {
    bucket: Arc<Bucket>,
    credentials: Arc<Credentials>,
    client: Client,
    name: String,
    size: u64,
    at: u64,
}

impl ChunkReader for RangeReader {
    fn next_chunk(&mut self) -> BoxFuture<'_, io::Result<Option<Vec<u8>>>> {
        Box::pin(async move {
            if self.at >= self.size {
                return Ok(None);
            }
            let last = self.size.min(self.at + RANGE_BYTES) - 1;
            let url = self
                .bucket
                .get_object(Some(&self.credentials), &self.name)
                .sign(SIGNED_FOR);
            let range = vec![("range", format!("bytes={}-{last}", self.at))];
            let answer = self
                .client
                .send(Method::Get, url, range, Vec::new())
                .await?;
            let body = accepted(answer, Method::Get)?.body;
            if body.is_empty() {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
            }
            self.at += body.len() as u64;
            Ok(Some(body))
        })
    }
}
