//! The server's side of a preview: runs `bugaboo preview` as a child process, gives it the bytes of
//! the file on its standard input, waits for it for at most [`TIME_LIMIT`], and accepts only a small
//! PNG on its standard output (ADR-0032 §4), or, when it reads the text of a file for search, UTF-8
//! text of at most [`FILE_TEXT_MAX_BYTES`]. The child gets nothing else: no environment, no path
//! of the file, the folder of the previews as its working folder. On its standard error it says how
//! far the kernel shut it in; the command keeps the last answer for the status page
//! ([`ShutInSeen`]) and logs it once when the child is not shut in fully.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bb_core::files::{ChildWork, FILE_TEXT_MAX_BYTES, PreviewKind, ShutIn, TextKind};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::process::Command;

use super::{MAX_OUTPUT_BYTES, TIME_LIMIT, shut_in_in};

/// The first bytes of every PNG.
const PNG_SIGNATURE: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// The most the server reads of what a child writes on its standard error: its report is one short
/// line, and the rest is not read.
const MAX_REPORT_BYTES: u64 = 256;

/// On Windows a child of a service must not open a console window.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// How the child is started: the program and the arguments before the kind of preview, the input
/// and the output (for the server, `bugaboo` and `preview`).
#[derive(Clone, Debug)]
pub struct PreviewCommand {
    runner: Runner,
    time_limit: Duration,
    shut_in: ShutInSeen,
}

/// How far the kernel shut the children of one command in, by the report of the last child that
/// gave one: `None` before the first, and on systems where the child is not shut in. Clones share
/// what they hold.
#[derive(Clone, Debug, Default)]
pub struct ShutInSeen(Arc<Mutex<Option<ShutIn>>>);

impl ShutInSeen {
    /// The report of the last child that gave one.
    #[must_use]
    pub fn last(&self) -> Option<ShutIn> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps a report, and logs it once when it is new and the child was not shut in fully.
    pub fn record(&self, shut_in: ShutIn) {
        let before = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .replace(shut_in);
        if before != Some(shut_in) && shut_in != ShutIn::Fully {
            tracing::warn!(
                shut_in = shut_in.code(),
                "the kernel did not shut the child of a preview in fully (Landlock): the limits of the system still hold"
            );
        }
    }
}

/// Who creates the preview.
#[derive(Clone, Debug)]
enum Runner {
    /// A child process: the program and the arguments before the kind, the input and the output.
    Child {
        program: PathBuf,
        arguments: Vec<OsString>,
    },
    /// The process that asks makes the preview itself: the tests of the server and the developer tool
    /// that makes the sample (the feature `testing`).
    #[cfg(any(test, feature = "testing"))]
    InProcess,
}

impl PreviewCommand {
    /// A command that starts `program` with `arguments` first.
    #[must_use]
    pub fn new(program: impl Into<PathBuf>, arguments: &[&str]) -> Self {
        Self {
            runner: Runner::Child {
                program: program.into(),
                arguments: arguments.iter().map(OsString::from).collect(),
            },
            time_limit: TIME_LIMIT,
            shut_in: ShutInSeen::default(),
        }
    }

    /// A command that makes the preview in the process that asks, without a child (the tests of the
    /// server and the developer tool that makes the sample, never the program that ships; the limits
    /// on pixels, size and output still hold, a crash is not survived).
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn in_process() -> Self {
        Self {
            runner: Runner::InProcess,
            time_limit: TIME_LIMIT,
            shut_in: ShutInSeen::default(),
        }
    }

    /// The command that starts this very program with its subcommand `preview`.
    ///
    /// # Errors
    /// The error of the system when it cannot say which program is running.
    pub fn of_this_program(subcommand: &str) -> io::Result<Self> {
        Ok(Self::new(std::env::current_exe()?, &[subcommand]))
    }

    /// The same command, held to another time than [`TIME_LIMIT`] (the tests of the limit).
    #[must_use]
    pub const fn within(mut self, time_limit: Duration) -> Self {
        self.time_limit = time_limit;
        self
    }

    /// What the children of this command said about how far they are shut in; it follows the
    /// children started after it is taken.
    #[must_use]
    pub fn shut_in_seen(&self) -> ShutInSeen {
        self.shut_in.clone()
    }
}

/// What came of running the child.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewOutcome {
    /// The child wrote a small PNG.
    Created,
    /// The child ended without a preview: it refused the file (with the exit code it gave) or
    /// crashed (no code).
    Without(Option<i32>),
    /// The child took longer than the limit and was stopped.
    TimedOut,
}

/// Runs the child on the file at `input` and leaves the preview in `output`, which is written here
/// and not by the child, and only when what the child sent is a small PNG.
///
/// # Errors
/// The error of the system when the child cannot be started or the preview cannot be written.
pub async fn create(
    command: &PreviewCommand,
    kind: PreviewKind,
    input: &Path,
    output: &Path,
) -> io::Result<PreviewOutcome> {
    let work = output.parent().unwrap_or_else(|| Path::new("."));
    let (outcome, sent) = run(command, ChildWork::Preview(kind), input, work).await?;
    if outcome != PreviewOutcome::Created {
        return Ok(outcome);
    }
    if !is_small_png(&sent) {
        return Ok(PreviewOutcome::Without(Some(0)));
    }
    tokio::fs::write(output, &sent).await?;
    Ok(PreviewOutcome::Created)
}

/// Runs the child on the file at `input` to read its text (DOC-05), in the folder `work`: the text,
/// cut to [`FILE_TEXT_MAX_BYTES`], or `None` when the child gave none (it refused the file, crashed,
/// took too long, or sent what is not UTF-8), with how the child ended.
///
/// # Errors
/// The error of the system when the child cannot be started.
pub async fn read_text(
    command: &PreviewCommand,
    kind: TextKind,
    input: &Path,
    work: &Path,
) -> io::Result<(PreviewOutcome, Option<String>)> {
    let (outcome, sent) = run(command, ChildWork::Text(kind), input, work).await?;
    if outcome != PreviewOutcome::Created {
        return Ok((outcome, None));
    }
    Ok((outcome, text_within_limit(sent)))
}

/// The text the child sent, cut to [`FILE_TEXT_MAX_BYTES`] at a character; `None` when it is not
/// UTF-8.
fn text_within_limit(mut sent: Vec<u8>) -> Option<String> {
    sent.truncate(usize::try_from(FILE_TEXT_MAX_BYTES).unwrap_or(usize::MAX));
    let text = match String::from_utf8(sent) {
        Ok(text) => text,
        Err(error) if error.utf8_error().error_len().is_none() => {
            let valid = error.utf8_error().valid_up_to();
            let mut bytes = error.into_bytes();
            bytes.truncate(valid);
            String::from_utf8(bytes).ok()?
        }
        Err(_) => return None,
    };
    // What a child sends is held to the rule of the child again.
    Some(super::text::without_controls(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_05_the_server_keeps_no_control_character_of_what_a_child_sends() {
        let sent = "Zeile\u{0}eins\u{1b}[31m\u{85}\nzwei\tdrei"
            .as_bytes()
            .to_vec();
        assert_eq!(
            text_within_limit(sent).as_deref(),
            Some("Zeileeins[31m\nzwei\tdrei")
        );
        assert_eq!(text_within_limit(vec![0xff, b'a']), None);
    }
}

/// The most the server reads of what the child sends for a work: one byte more than it accepts,
/// so a bigger answer is seen as bigger.
const fn most_sent(work: ChildWork) -> u64 {
    match work {
        ChildWork::Preview(_) => MAX_OUTPUT_BYTES + 1,
        ChildWork::Text(_) => FILE_TEXT_MAX_BYTES + 1,
    }
}

/// Runs the work in a child, or in this process for the tests, and answers what came of it and what
/// it sent.
async fn run(
    command: &PreviewCommand,
    work: ChildWork,
    input: &Path,
    folder: &Path,
) -> io::Result<(PreviewOutcome, Vec<u8>)> {
    match &command.runner {
        Runner::Child { program, arguments } => {
            run_child(program, arguments, command, work, input, folder).await
        }
        #[cfg(any(test, feature = "testing"))]
        Runner::InProcess => {
            let bytes = tokio::fs::read(input).await?;
            let (code, sent) = tokio::task::spawn_blocking(move || {
                let mut sent = Vec::new();
                let code = super::run_streams(work, &bytes[..], &mut sent);
                (code, sent)
            })
            .await
            .map_err(io::Error::other)?;
            Ok(if code == 0 {
                (PreviewOutcome::Created, sent)
            } else {
                (PreviewOutcome::Without(Some(code)), sent)
            })
        }
    }
}

/// Starts the child with nothing of the server's, feeds it the file, collects what it sends (never
/// more than the work accepts and one byte) and what it reports, and waits for it, for at most the
/// time limit of the command.
async fn run_child(
    program: &Path,
    arguments: &[OsString],
    command: &PreviewCommand,
    work: ChildWork,
    input: &Path,
    folder: &Path,
) -> io::Result<(PreviewOutcome, Vec<u8>)> {
    let mut process = Command::new(program);
    process
        .args(arguments)
        .arg(work.code())
        .env_clear()
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    process.creation_flags(CREATE_NO_WINDOW);
    let mut child = process.spawn()?;
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    // The file goes to the child piece by piece, and the pipe is closed after it. A child that
    // ends before it has read everything makes this fail, which is not worth knowing.
    let feed = async {
        if let (Some(mut stdin), Ok(mut file)) = (stdin, tokio::fs::File::open(input).await) {
            tokio::io::copy(&mut file, &mut stdin).await.ok();
            stdin.shutdown().await.ok();
        }
    };
    // One byte more than the work may send is read, so an answer that is bigger is seen as bigger;
    // the pipe is closed after that, so a child that goes on writing ends.
    let collect = async {
        let mut sent = Vec::new();
        if let Some(stdout) = stdout {
            stdout
                .take(most_sent(work))
                .read_to_end(&mut sent)
                .await
                .ok();
        }
        sent
    };
    // The report is one short line; the pipe is closed after the most that is read of it.
    let report = async {
        let mut said = Vec::new();
        if let Some(stderr) = stderr {
            stderr
                .take(MAX_REPORT_BYTES)
                .read_to_end(&mut said)
                .await
                .ok();
        }
        if let Some(shut_in) = shut_in_in(&String::from_utf8_lossy(&said)) {
            command.shut_in.record(shut_in);
        }
    };
    let run = async {
        let ((), sent, ()) = tokio::join!(feed, collect, report);
        (child.wait().await, sent)
    };
    if let Ok((status, sent)) = tokio::time::timeout(command.time_limit, run).await {
        return Ok((
            match status?.code() {
                Some(0) => PreviewOutcome::Created,
                code => PreviewOutcome::Without(code),
            },
            sent,
        ));
    }
    // Stopping a child that is already gone is no error worth knowing.
    child.kill().await.ok();
    Ok((PreviewOutcome::TimedOut, Vec::new()))
}

/// Whether the bytes are a PNG no bigger than [`MAX_OUTPUT_BYTES`].
fn is_small_png(bytes: &[u8]) -> bool {
    u64::try_from(bytes.len()).is_ok_and(|length| length <= MAX_OUTPUT_BYTES)
        && bytes.starts_with(PNG_SIGNATURE)
}
