//! Bugaboo's own client of the ClamAV daemon (`clamd`, ATT-05, ADR-0052 decision 7): it implements
//! the port `VirusScanner` of `bb-app` with three short commands of the daemon's protocol, written
//! here and with no library, because a library would read a hostile file's answer for us.
//!
//! - `zVERSION`: the version, for *Check now* and for not checking a clean file again.
//! - `zINSTREAM`: the bytes of a file in chunks of at most [`STREAM_CHUNK_BYTES`] (each with its
//!   length as four bytes in network order, the last one empty), then the answer
//!   `stream: OK` or `stream: <name> FOUND`.
//!
//! Every answer is read up to its NUL with a size limit ([`ANSWER_MAX_BYTES`]), and every exchange
//! has a time limit ([`VERSION_TIME_LIMIT`], [`SCAN_TIME_LIMIT`]). Whatever is not clean or found
//! (no connection, no answer in time, too much, anything else) is a [`CheckProblem`]: the file
//! waits. The daemon is reached by TCP, or on Linux by a Unix socket.

use std::time::Duration;

use bb_app::files::{FileBody, ScanAnswer, VirusScanner};
use bb_app::ports::BoxFuture;
use bb_core::file_check::{CheckProblem, ScannerAddress, ScannerText};
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};

/// The most bytes of one chunk of a stream: far below the smallest stream limit a daemon can be
/// set to, so a chunk is never refused for its size.
pub(crate) const STREAM_CHUNK_BYTES: usize = 64 * 1024;

/// The most bytes of an answer of the daemon, its NUL included. Its real answers are a line; a
/// longer one is not an answer.
pub(crate) const ANSWER_MAX_BYTES: usize = 1024;

/// How long the daemon may take to take the connection.
pub(crate) const CONNECT_TIME_LIMIT: Duration = Duration::from_secs(5);

/// How long asking the version may take in all.
pub(crate) const VERSION_TIME_LIMIT: Duration = Duration::from_secs(10);

/// How long sending a file and reading the answer may take in all: enough for the biggest file
/// the settings allow on a daemon of the same network.
pub(crate) const SCAN_TIME_LIMIT: Duration = Duration::from_mins(5);

/// What the answer of a clean stream is.
const CLEAN: &str = "stream: OK";
/// What the answer of a stream that holds something starts and ends with.
const STREAM: &str = "stream: ";
const FOUND: &str = " FOUND";
/// What the daemon answers when a stream is longer than its limit (`StreamMaxLength`).
const TOO_BIG: &str = "size limit exceeded";

/// The client of the ClamAV daemon.
#[derive(Clone, Copy, Debug)]
pub struct ClamdScanner {
    version_limit: Duration,
    scan_limit: Duration,
}

impl Default for ClamdScanner {
    fn default() -> Self {
        Self {
            version_limit: VERSION_TIME_LIMIT,
            scan_limit: SCAN_TIME_LIMIT,
        }
    }
}

impl ClamdScanner {
    /// A client whose every exchange ends after `limit`: for the tests, which cannot wait minutes
    /// for a daemon that hangs.
    #[must_use]
    pub const fn within(limit: Duration) -> Self {
        Self {
            version_limit: limit,
            scan_limit: limit,
        }
    }
}

/// A connection to the daemon, by TCP or by a Unix socket.
trait Connection: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Connection for T {}

async fn connect(address: &ScannerAddress) -> Result<Box<dyn Connection>, CheckProblem> {
    let connecting = async {
        match address {
            ScannerAddress::Tcp { host, port } => {
                let stream = tokio::net::TcpStream::connect((host.as_str(), *port)).await?;
                Ok::<Box<dyn Connection>, std::io::Error>(Box::new(stream))
            }
            #[cfg(target_os = "linux")]
            ScannerAddress::Unix(path) => {
                let stream = tokio::net::UnixStream::connect(path).await?;
                Ok::<Box<dyn Connection>, std::io::Error>(Box::new(stream))
            }
            #[cfg(not(target_os = "linux"))]
            ScannerAddress::Unix(_) => Err(std::io::Error::from(std::io::ErrorKind::Unsupported)),
        }
    };
    match tokio::time::timeout(CONNECT_TIME_LIMIT, connecting).await {
        Ok(Ok(connection)) => Ok(connection),
        Ok(Err(_)) => Err(CheckProblem::NoAnswer),
        Err(_) => Err(CheckProblem::TooLate),
    }
}

/// Reads an answer up to its NUL (or the end of the connection), at most [`ANSWER_MAX_BYTES`].
async fn answer(connection: &mut dyn Connection) -> Result<String, CheckProblem> {
    let mut read = Vec::new();
    let mut buffer = [0_u8; 256];
    loop {
        let count = connection
            .read(&mut buffer)
            .await
            .map_err(|_| CheckProblem::NoAnswer)?;
        if count == 0 {
            break;
        }
        read.extend_from_slice(&buffer[..count]);
        if let Some(end) = read.iter().position(|byte| *byte == 0) {
            read.truncate(end);
            break;
        }
        if read.len() >= ANSWER_MAX_BYTES {
            return Err(CheckProblem::StrangeAnswer);
        }
    }
    if read.is_empty() {
        return Err(CheckProblem::NoAnswer);
    }
    String::from_utf8(read).map_err(|_| CheckProblem::StrangeAnswer)
}

/// What an answer to `zINSTREAM` says.
fn scan_answer(text: &str) -> Result<ScanAnswer, CheckProblem> {
    let text = text.trim_end_matches(['\n', '\r']);
    if text == CLEAN {
        return Ok(ScanAnswer::Clean);
    }
    if text.contains(TOO_BIG) {
        return Err(CheckProblem::TooBig);
    }
    text.strip_prefix(STREAM)
        .and_then(|rest| rest.strip_suffix(FOUND))
        .and_then(ScannerText::new)
        .map(ScanAnswer::Found)
        .ok_or(CheckProblem::StrangeAnswer)
}

/// Asks the version.
async fn ask_version(address: &ScannerAddress) -> Result<ScannerText, CheckProblem> {
    let mut connection = connect(address).await?;
    connection
        .write_all(b"zVERSION\0")
        .await
        .map_err(|_| CheckProblem::NoAnswer)?;
    let text = answer(connection.as_mut()).await?;
    ScannerText::new(&text).ok_or(CheckProblem::StrangeAnswer)
}

/// Sends the chunks of `body` and the empty chunk at the end.
async fn send_stream(connection: &mut dyn Connection, mut body: FileBody) -> std::io::Result<()> {
    connection.write_all(b"zINSTREAM\0").await?;
    while let Some(piece) = body.reader.next_chunk().await? {
        for chunk in piece.chunks(STREAM_CHUNK_BYTES) {
            let length = u32::try_from(chunk.len()).map_err(std::io::Error::other)?;
            connection.write_all(&length.to_be_bytes()).await?;
            connection.write_all(chunk).await?;
        }
    }
    connection.write_all(&0_u32.to_be_bytes()).await?;
    connection.flush().await
}

/// Sends a file and reads the answer. A daemon that stops reading (a stream over its limit) may
/// still say why, so the answer is read after a failed send too.
async fn scan_body(address: &ScannerAddress, body: FileBody) -> Result<ScanAnswer, CheckProblem> {
    let mut connection = connect(address).await?;
    if let Err(error) = send_stream(connection.as_mut(), body).await {
        tracing::debug!(cause = %error, "the virus scanner stopped taking the file");
    }
    scan_answer(&answer(connection.as_mut()).await?)
}

impl VirusScanner for ClamdScanner {
    fn version<'a>(
        &'a self,
        address: &'a ScannerAddress,
    ) -> BoxFuture<'a, Result<ScannerText, CheckProblem>> {
        Box::pin(async move {
            tokio::time::timeout(self.version_limit, ask_version(address))
                .await
                .unwrap_or(Err(CheckProblem::TooLate))
        })
    }

    fn scan<'a>(
        &'a self,
        address: &'a ScannerAddress,
        body: FileBody,
    ) -> BoxFuture<'a, Result<ScanAnswer, CheckProblem>> {
        Box::pin(async move {
            tokio::time::timeout(self.scan_limit, scan_body(address, body))
                .await
                .unwrap_or(Err(CheckProblem::TooLate))
        })
    }
}

#[cfg(test)]
mod tests;
