//! A fake S3-compatible server for the tests of the second file store (ATT-06, ADR-0052 decision
//! 8): the few calls the adapter makes, in memory, on a port of this computer that the system
//! gives. Nothing is installed and nothing leaves the computer.
//!
//! It speaks just enough HTTP/1.1 for one client: a request with a `Content-Length`, an answer with
//! one, and the connection kept for the next request. Addresses are path style
//! (`/<bucket>/<key>`). It does not check signatures, only that every request carries one.
//!
//! The calls: `PUT` an object, `GET` it (all of it or a `Range`), `HEAD`, `DELETE` (one, or several
//! by `POST ?delete`), and the four calls of an upload in parts (start, part, finish, give up).

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::{TcpListener, TcpStream};

/// The bucket the tests use.
pub const BUCKET: &str = "bugaboo-test";

/// What the fake holds.
#[derive(Default)]
struct State {
    /// Every object, by its key (without the bucket).
    objects: BTreeMap<String, Vec<u8>>,
    /// The uploads in parts that were started: their parts by number.
    uploads: HashMap<String, BTreeMap<u32, Vec<u8>>>,
    /// How many more objects may be written before every write is refused; `None` for no limit.
    writes_left: Option<usize>,
    /// Whether a request came without a signature.
    unsigned: bool,
    /// The number of the next upload in parts.
    next_upload: u64,
}

/// A fake S3-compatible server that runs while it is kept.
pub struct FakeS3 {
    address: String,
    state: Arc<Mutex<State>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for FakeS3 {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl FakeS3 {
    /// Starts the server on a free port of this computer.
    ///
    /// # Errors
    ///
    /// When no port can be had.
    pub async fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = format!("http://{}", listener.local_addr()?);
        let state = Arc::new(Mutex::new(State::default()));
        let shared = Arc::clone(&state);
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, Arc::clone(&shared)));
            }
        });
        Ok(Self {
            address,
            state,
            task,
        })
    }

    /// The address of the server, `http://127.0.0.1:<port>`.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The keys of every object, in order.
    #[must_use]
    pub fn keys(&self) -> Vec<String> {
        self.state().objects.keys().cloned().collect()
    }

    /// The bytes of an object.
    #[must_use]
    pub fn object(&self, key: &str) -> Option<Vec<u8>> {
        self.state().objects.get(key).cloned()
    }

    /// Puts other bytes in place of an object: a store that changed under the server.
    pub fn replace(&self, key: &str, bytes: &[u8]) {
        self.state().objects.insert(key.to_owned(), bytes.to_vec());
    }

    /// Refuses every write after `count` more objects: a store that stops half way.
    pub fn refuse_writes_after(&self, count: usize) {
        self.state().writes_left = Some(count);
    }

    /// Takes every write again.
    pub fn take_writes(&self) {
        self.state().writes_left = None;
    }

    /// Whether every request so far carried a signature.
    #[must_use]
    pub fn every_request_signed(&self) -> bool {
        !self.state().unsigned
    }
}

/// One request: what the fake needs of it.
struct Request {
    method: String,
    /// The key, without the bucket.
    key: String,
    query: HashMap<String, String>,
    range: Option<(u64, Option<u64>)>,
    body: Vec<u8>,
    /// Whether it carried a signature.
    signed: bool,
}

/// One answer.
struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    /// The length to name in a `HEAD` answer, which has no body.
    length: Option<usize>,
}

impl Answer {
    fn status(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
            length: None,
        }
    }

    fn with_body(status: u16, body: Vec<u8>) -> Self {
        Self {
            body,
            ..Self::status(status)
        }
    }

    fn header(mut self, name: &str, value: String) -> Self {
        self.headers.push((name.to_owned(), value));
        self
    }

    fn not_found() -> Self {
        Self::with_body(
            404,
            b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><Error><Code>NoSuchKey</Code></Error>"
                .to_vec(),
        )
    }

    fn refused() -> Self {
        Self::with_body(
            403,
            b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><Error><Code>AccessDenied</Code></Error>"
                .to_vec(),
        )
    }
}

/// The tag of an object's content: the same content, the same tag.
fn tag_of(bytes: &[u8]) -> String {
    let sum = bytes.iter().fold(0_u64, |sum, byte| {
        sum.wrapping_mul(31).wrapping_add(u64::from(*byte))
    });
    format!("\"{sum:016x}-{}\"", bytes.len())
}

async fn serve(stream: TcpStream, state: Arc<Mutex<State>>) {
    let mut stream = BufReader::new(stream);
    while let Some(request) = read_request(&mut stream).await {
        let head_only = request.method == "HEAD";
        let answer = {
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            answer(&mut state, request)
        };
        if write_answer(stream.get_mut(), answer, head_only)
            .await
            .is_err()
        {
            return;
        }
    }
}

async fn read_request(stream: &mut BufReader<TcpStream>) -> Option<Request> {
    let mut line = String::new();
    if stream.read_line(&mut line).await.ok()? == 0 {
        return None;
    }
    let mut words = line.split_whitespace();
    let method = words.next()?.to_owned();
    let target = words.next()?.to_owned();
    let mut length = 0_usize;
    let mut range = None;
    let mut signed = false;
    loop {
        let mut header = String::new();
        stream.read_line(&mut header).await.ok()?;
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        let (name, value) = header.split_once(':')?;
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().ok()?,
            "range" => range = parse_range(value),
            "authorization" => signed = !value.is_empty(),
            _ => {}
        }
    }
    let mut body = vec![0_u8; length];
    stream.read_exact(&mut body).await.ok()?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let key = path
        .trim_start_matches('/')
        .split_once('/')
        .map(|(_, key)| percent_decoded(key))
        .unwrap_or_default();
    let query = query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (name.to_owned(), percent_decoded(value))
        })
        .collect();
    Some(Request {
        method,
        key,
        query,
        range,
        body,
        signed,
    })
}

/// `bytes=<start>-<end>` or `bytes=<start>-`.
fn parse_range(value: &str) -> Option<(u64, Option<u64>)> {
    let (start, end) = value.strip_prefix("bytes=")?.split_once('-')?;
    Some((start.parse().ok()?, end.parse().ok()))
}

fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let decoded = (bytes[index] == b'%')
            .then(|| text.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        if let Some(byte) = decoded {
            out.push(byte);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn answer(state: &mut State, request: Request) -> Answer {
    state.unsigned |= !request.signed;
    let upload = request.query.get("uploadId").cloned();
    match (request.method.as_str(), upload) {
        ("POST", None) if request.query.contains_key("uploads") => {
            state.next_upload += 1;
            let id = format!("upload-{}", state.next_upload);
            state.uploads.insert(id.clone(), BTreeMap::new());
            Answer::with_body(
                200,
                format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?><InitiateMultipartUploadResult><Bucket>{BUCKET}</Bucket><Key>{}</Key><UploadId>{id}</UploadId></InitiateMultipartUploadResult>",
                    request.key
                )
                .into_bytes(),
            )
        }
        ("POST", None) if request.query.contains_key("delete") => {
            let body = String::from_utf8_lossy(&request.body);
            let mut deleted = String::new();
            for key in body
                .split("<Key>")
                .skip(1)
                .filter_map(|rest| rest.split_once("</Key>"))
            {
                state.objects.remove(key.0);
                let _ = write!(deleted, "<Deleted><Key>{}</Key></Deleted>", key.0);
            }
            Answer::with_body(
                200,
                format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?><DeleteResult>{deleted}</DeleteResult>"
                )
                .into_bytes(),
            )
        }
        ("PUT", Some(id)) => {
            let number = request
                .query
                .get("partNumber")
                .and_then(|number| number.parse().ok());
            match (state.uploads.get_mut(&id), number) {
                (Some(parts), Some(number)) => {
                    let tag = tag_of(&request.body);
                    parts.insert(number, request.body);
                    Answer::status(200).header("ETag", tag)
                }
                _ => Answer::not_found(),
            }
        }
        ("POST", Some(id)) => {
            if !take_write(state) {
                return Answer::refused();
            }
            let Some(parts) = state.uploads.remove(&id) else {
                return Answer::not_found();
            };
            let whole: Vec<u8> = parts.into_values().flatten().collect();
            let tag = tag_of(&whole);
            state.objects.insert(request.key.clone(), whole);
            Answer::with_body(
                200,
                format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?><CompleteMultipartUploadResult><Bucket>{BUCKET}</Bucket><Key>{}</Key><ETag>{}</ETag></CompleteMultipartUploadResult>",
                    request.key,
                    tag.replace('"', "&quot;")
                )
                .into_bytes(),
            )
        }
        ("DELETE", Some(id)) => {
            state.uploads.remove(&id);
            Answer::status(204)
        }
        ("PUT", None) => {
            if !take_write(state) {
                return Answer::refused();
            }
            let tag = tag_of(&request.body);
            state.objects.insert(request.key, request.body);
            Answer::status(200).header("ETag", tag)
        }
        ("GET" | "HEAD", None) => read(state, &request),
        ("DELETE", None) => {
            state.objects.remove(&request.key);
            Answer::status(204)
        }
        _ => Answer::status(400),
    }
}

/// Whether one more object may be written, counting it.
fn take_write(state: &mut State) -> bool {
    match &mut state.writes_left {
        None => true,
        Some(0) => false,
        Some(left) => {
            *left -= 1;
            true
        }
    }
}

fn read(state: &State, request: &Request) -> Answer {
    let Some(object) = state.objects.get(&request.key) else {
        return Answer::not_found();
    };
    let size = object.len() as u64;
    let tag = tag_of(object);
    let Some((start, end)) = request.range else {
        let mut answer = Answer::with_body(200, object.clone()).header("ETag", tag);
        answer.length = Some(object.len());
        return answer;
    };
    let last = end
        .unwrap_or(size.saturating_sub(1))
        .min(size.saturating_sub(1));
    if start >= size || last < start {
        return Answer::status(416).header("Content-Range", format!("bytes */{size}"));
    }
    let (from, to) = (
        usize::try_from(start).unwrap_or(usize::MAX),
        usize::try_from(last).unwrap_or(usize::MAX),
    );
    Answer::with_body(206, object[from..=to].to_vec())
        .header("ETag", tag)
        .header("Content-Range", format!("bytes {start}-{last}/{size}"))
}

async fn write_answer(
    stream: &mut TcpStream,
    answer: Answer,
    head_only: bool,
) -> std::io::Result<()> {
    let length = answer.length.unwrap_or(answer.body.len());
    let mut head = format!(
        "HTTP/1.1 {} Fake\r\nContent-Length: {length}\r\nLast-Modified: Thu, 01 Jan 2026 00:00:00 GMT\r\n",
        answer.status
    );
    for (name, value) in &answer.headers {
        let _ = write!(head, "{name}: {value}\r\n");
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).await?;
    if !head_only {
        stream.write_all(&answer.body).await?;
    }
    stream.flush().await
}
