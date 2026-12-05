//! A fake ClamAV daemon for the tests of the virus check (ATT-05, ADR-0052): it listens on a free
//! port of the loopback address and speaks the part of the daemon's protocol Bugaboo uses,
//! `zVERSION` and `zINSTREAM`, so the client of `bb-files` is tried over a real connection and no
//! test needs ClamAV on the computer.
//!
//! It finds [`TEST_HARMFUL`] the way ClamAV finds the EICAR test string, and answers with the name
//! ClamAV gives that string. The real EICAR string is never written by a test: the virus scanner
//! of the computer that runs the tests would take the file away. What it does can be changed while
//! it runs ([`Behaviour`]): answer, hang, talk without end, close the connection, or take streams
//! only up to a limit.

use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

/// The stand-in for the EICAR test string: content that holds it is found harmful.
pub const TEST_HARMFUL: &str = "BUGABOO-HARMLESS-STAND-IN-FOR-THE-EICAR-TEST-STRING";

/// The name the fake gives what it found: the one ClamAV gives the EICAR test string.
pub const FOUND_NAME: &str = "Win.Test.EICAR_HDB-1";

/// The version the fake reports.
pub const VERSION: &str = "ClamAV 1.4.1/27500/Fake daemon";

/// How much a fake that talks without end writes before it stops.
const TALK_BYTES: usize = 1024 * 1024;

/// What the fake does with a connection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Behaviour {
    /// Answers like the daemon.
    #[default]
    Answer,
    /// Reads and never answers.
    Hang,
    /// Answers with a megabyte of text and no end.
    TalkTooMuch,
    /// Closes every connection at once.
    Close,
    /// Takes streams of at most this many bytes, like the daemon's `StreamMaxLength`.
    StreamLimit(usize),
}

/// A running fake daemon. It stops when it is dropped.
#[derive(Debug)]
pub struct FakeClamd {
    address: String,
    behaviour: Arc<Mutex<Behaviour>>,
    scans: Arc<AtomicUsize>,
    task: JoinHandle<()>,
}

impl FakeClamd {
    /// Starts a fake on a free port of the loopback address.
    ///
    /// # Errors
    /// The error of the system when no port can be taken.
    pub async fn start() -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let address = listener.local_addr()?.to_string();
        let behaviour = Arc::new(Mutex::new(Behaviour::default()));
        let scans = Arc::new(AtomicUsize::new(0));
        let task = tokio::spawn(serve(listener, Arc::clone(&behaviour), Arc::clone(&scans)));
        Ok(Self {
            address,
            behaviour,
            scans,
            task,
        })
    }

    /// Where it listens: `127.0.0.1:<port>`.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Changes what it does with the next connections.
    pub fn behave(&self, behaviour: Behaviour) {
        *self
            .behaviour
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = behaviour;
    }

    /// How many streams it answered so far.
    #[must_use]
    pub fn scans(&self) -> usize {
        self.scans.load(Ordering::SeqCst)
    }
}

impl Drop for FakeClamd {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn serve(listener: TcpListener, behaviour: Arc<Mutex<Behaviour>>, scans: Arc<AtomicUsize>) {
    while let Ok((stream, _)) = listener.accept().await {
        let now = *behaviour.lock().unwrap_or_else(PoisonError::into_inner);
        let scans = Arc::clone(&scans);
        tokio::spawn(async move {
            // A connection that fails ends; the client sees it as no answer.
            let _ = talk(stream, now, &scans).await;
        });
    }
}

/// Reads one command, up to its NUL.
async fn command(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut read = Vec::new();
    loop {
        let byte = stream.read_u8().await?;
        if byte == 0 {
            return Ok(read);
        }
        read.push(byte);
    }
}

/// Reads the chunks of a stream up to the empty one; `None` when it went past `limit`. The rest of
/// a stream over the limit is read and thrown away, so the answer reaches the client before the
/// connection closes.
async fn stream_body(stream: &mut TcpStream, limit: Option<usize>) -> io::Result<Option<Vec<u8>>> {
    let mut body = Vec::new();
    let mut over = false;
    loop {
        let length = usize::try_from(stream.read_u32().await?).unwrap_or(usize::MAX);
        if length == 0 {
            return Ok((!over).then_some(body));
        }
        let start = body.len();
        body.resize(start + length, 0);
        stream.read_exact(&mut body[start..]).await?;
        if limit.is_some_and(|limit| body.len() > limit) {
            over = true;
            body.clear();
        }
    }
}

fn holds(body: &[u8], needle: &[u8]) -> bool {
    body.windows(needle.len()).any(|window| window == needle)
}

async fn talk(mut stream: TcpStream, behaviour: Behaviour, scans: &AtomicUsize) -> io::Result<()> {
    if behaviour == Behaviour::Close {
        return stream.shutdown().await;
    }
    let asked = command(&mut stream).await?;
    if behaviour == Behaviour::Hang {
        // Reads whatever comes and never answers.
        let mut sink = [0_u8; 4096];
        while stream.read(&mut sink).await? > 0 {}
        return Ok(());
    }
    if behaviour == Behaviour::TalkTooMuch {
        if asked == b"zINSTREAM" {
            stream_body(&mut stream, None).await?;
        }
        let mut talk = vec![b'a'; TALK_BYTES];
        talk.splice(0..0, b"stream: ".iter().copied());
        return stream.write_all(&talk).await;
    }
    let answer = match asked.as_slice() {
        b"zVERSION" => VERSION.to_owned(),
        b"zINSTREAM" => {
            let limit = match behaviour {
                Behaviour::StreamLimit(limit) => Some(limit),
                _ => None,
            };
            match stream_body(&mut stream, limit).await? {
                None => "INSTREAM size limit exceeded. ERROR".to_owned(),
                Some(body) => {
                    scans.fetch_add(1, Ordering::SeqCst);
                    if holds(&body, TEST_HARMFUL.as_bytes()) {
                        format!("stream: {FOUND_NAME} FOUND")
                    } else {
                        "stream: OK".to_owned()
                    }
                }
            }
        }
        _ => "UNKNOWN COMMAND".to_owned(),
    };
    stream.write_all(answer.as_bytes()).await?;
    stream.write_all(&[0]).await?;
    stream.shutdown().await
}
