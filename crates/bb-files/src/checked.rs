//! Every file read back from a store is checked against its SHA-256 as it streams (ADR-0052,
//! decision 9): a store can lose a file, answer with other bytes, or change under the server.
//!
//! The reader holds the last piece back until the end: only when the hash and the size of all
//! that was read are the ones the file is named by does the last piece go out. A file with other
//! bytes ends in an error before its end, so nobody is ever given it whole; the mismatch is logged
//! and counted for the status page.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use bb_app::files::ChunkReader;
use bb_app::ports::BoxFuture;
use bb_core::hex;
use bb_core::security_log::Digest;
use sha2::{Digest as _, Sha256};

/// How many files were read back with other bytes than they are named by, since the server
/// started: the status page shows it.
#[derive(Debug, Default)]
pub(crate) struct ReadFailures(AtomicU64);

impl ReadFailures {
    fn record(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }

    /// The count so far.
    #[must_use]
    pub(crate) fn count(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
}

/// The error of a file that was read back with other bytes: an error of the store.
pub(crate) fn other_bytes() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "a stored file was read back with other bytes",
    )
}

/// A reader that checks what it reads against the hash and the size the file is named by.
pub(crate) struct CheckedReader {
    inner: Box<dyn ChunkReader>,
    hasher: Sha256,
    read: u64,
    expected_hash: Digest,
    expected_size: u64,
    /// The piece read last, held back until the next one or the end.
    held: Option<Vec<u8>>,
    failures: Arc<ReadFailures>,
    done: bool,
}

impl CheckedReader {
    pub(crate) fn new(
        inner: Box<dyn ChunkReader>,
        hash: Digest,
        size: u64,
        failures: Arc<ReadFailures>,
    ) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
            read: 0,
            expected_hash: hash,
            expected_size: size,
            held: None,
            failures,
            done: false,
        }
    }

    fn mismatch(&mut self) -> io::Error {
        self.done = true;
        self.held = None;
        self.failures.record();
        tracing::error!(
            file = %hex::encode(self.expected_hash.as_bytes()),
            "a stored file was read back with other bytes and was not given"
        );
        other_bytes()
    }
}

impl ChunkReader for CheckedReader {
    fn next_chunk(&mut self) -> BoxFuture<'_, io::Result<Option<Vec<u8>>>> {
        Box::pin(async move {
            if self.done {
                return Ok(None);
            }
            loop {
                match self.inner.next_chunk().await? {
                    Some(piece) if piece.is_empty() => {}
                    Some(piece) => {
                        self.hasher.update(&piece);
                        self.read += piece.len() as u64;
                        if self.read > self.expected_size {
                            return Err(self.mismatch());
                        }
                        if let Some(earlier) = self.held.replace(piece) {
                            return Ok(Some(earlier));
                        }
                    }
                    None => {
                        let hash = Digest::new(std::mem::take(&mut self.hasher).finalize().into());
                        if hash != self.expected_hash || self.read != self.expected_size {
                            return Err(self.mismatch());
                        }
                        self.done = true;
                        return Ok(self.held.take());
                    }
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pieces(Vec<Vec<u8>>);

    impl ChunkReader for Pieces {
        fn next_chunk(&mut self) -> BoxFuture<'_, io::Result<Option<Vec<u8>>>> {
            Box::pin(async move { Ok((!self.0.is_empty()).then(|| self.0.remove(0))) })
        }
    }

    fn digest_of(bytes: &[u8]) -> Digest {
        Digest::new(Sha256::digest(bytes).into())
    }

    async fn read(pieces: &[&[u8]], named: &[u8]) -> (Vec<u8>, io::Result<()>, u64) {
        let failures = Arc::new(ReadFailures::default());
        let mut reader = CheckedReader::new(
            Box::new(Pieces(pieces.iter().map(|piece| piece.to_vec()).collect())),
            digest_of(named),
            named.len() as u64,
            Arc::clone(&failures),
        );
        let mut given = Vec::new();
        loop {
            match reader.next_chunk().await {
                Ok(Some(piece)) => given.extend(piece),
                Ok(None) => return (given, Ok(()), failures.count()),
                Err(error) => return (given, Err(error), failures.count()),
            }
        }
    }

    #[tokio::test]
    async fn att_06_a_file_with_its_own_bytes_is_given_whole() {
        let (given, result, failures) = read(&[b"Hello, ", b"", b"world"], b"Hello, world").await;
        assert_eq!(given, b"Hello, world");
        assert!(result.is_ok());
        assert_eq!(failures, 0);
    }

    #[tokio::test]
    async fn att_06_a_file_with_other_bytes_ends_in_an_error_before_its_end() {
        for pieces in [
            &[&b"Hello, "[..], b"World"][..],
            &[b"Hello, ", b"world", b"!"],
            &[b"Hello"],
        ] {
            let (given, result, failures) = read(pieces, b"Hello, world").await;
            assert!(given.len() < 12, "never given whole: {given:?}");
            assert_eq!(
                result.unwrap_err().kind(),
                io::ErrorKind::InvalidData,
                "{pieces:?}"
            );
            assert_eq!(failures, 1);
        }
    }
}
