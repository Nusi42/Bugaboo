//! The port of the virus scanner (ATT-05, ADR-0052): what the check of a file needs from a ClamAV
//! daemon. The adapter is `bb-files` (Bugaboo's own client of the daemon's protocol); the use
//! cases know only this trait, and they hand it the bytes of a file as the file store reads them,
//! so the check works the same on every store.
//!
//! An answer is clean, or what the scanner found; anything else is a [`CheckProblem`], and the
//! file waits (fail closed).

use bb_core::file_check::{CheckProblem, ScannerAddress, ScannerText};

use super::file_store::FileBody;
use crate::ports::BoxFuture;

/// What the scanner said about a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScanAnswer {
    /// It found nothing.
    Clean,
    /// It found something harmful, with the name it gives it.
    Found(ScannerText),
}

/// The scanner of a server.
pub trait VirusScanner: Send + Sync {
    /// The version the scanner at `address` reports: what *Check now* shows, and what a clean
    /// file is not checked again by.
    fn version<'a>(
        &'a self,
        address: &'a ScannerAddress,
    ) -> BoxFuture<'a, Result<ScannerText, CheckProblem>>;

    /// Sends the bytes of a file to the scanner at `address` and reads its answer, within the time
    /// and size limits of the adapter.
    fn scan<'a>(
        &'a self,
        address: &'a ScannerAddress,
        body: FileBody,
    ) -> BoxFuture<'a, Result<ScanAnswer, CheckProblem>>;
}

/// The scanner of a server that has none wired in: it never answers, so a file that waits for its
/// check goes on waiting.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoVirusScanner;

impl VirusScanner for NoVirusScanner {
    fn version<'a>(
        &'a self,
        _address: &'a ScannerAddress,
    ) -> BoxFuture<'a, Result<ScannerText, CheckProblem>> {
        Box::pin(async { Err(CheckProblem::NoAnswer) })
    }

    fn scan<'a>(
        &'a self,
        _address: &'a ScannerAddress,
        _body: FileBody,
    ) -> BoxFuture<'a, Result<ScanAnswer, CheckProblem>> {
        Box::pin(async { Err(CheckProblem::NoAnswer) })
    }
}
