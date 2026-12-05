//! The virus scanner of the tests of the use cases: it answers clean, finds what holds
//! [`HARMFUL`], or gives no answer while it is down. Clones share their state, so a test keeps one
//! and hands the other to the services.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bb_core::file_check::{CheckProblem, ScannerAddress, ScannerText};

use crate::files::{FileBody, ScanAnswer, VirusScanner};
use crate::ports::BoxFuture;

/// What the fake finds harmful.
pub(crate) const HARMFUL: &[u8] = b"harmful test content";

/// The version the fake reports.
pub(crate) const VERSION: &str = "Fake scanner 1";

/// The name the fake gives what it found.
pub(crate) const FOUND: &str = "Test.Harmful";

#[derive(Clone, Debug, Default)]
pub(crate) struct FakeScanner {
    down: Arc<AtomicBool>,
}

impl FakeScanner {
    /// Makes the fake give no answer (`true`) or answer again.
    pub(crate) fn down(&self, down: bool) {
        self.down.store(down, Ordering::SeqCst);
    }

    fn answers(&self) -> Result<(), CheckProblem> {
        if self.down.load(Ordering::SeqCst) {
            Err(CheckProblem::NoAnswer)
        } else {
            Ok(())
        }
    }
}

fn text(sent: &str) -> Result<ScannerText, CheckProblem> {
    ScannerText::new(sent).ok_or(CheckProblem::StrangeAnswer)
}

impl VirusScanner for FakeScanner {
    fn version<'a>(
        &'a self,
        _address: &'a ScannerAddress,
    ) -> BoxFuture<'a, Result<ScannerText, CheckProblem>> {
        Box::pin(async move {
            self.answers()?;
            text(VERSION)
        })
    }

    fn scan<'a>(
        &'a self,
        _address: &'a ScannerAddress,
        mut body: FileBody,
    ) -> BoxFuture<'a, Result<ScanAnswer, CheckProblem>> {
        Box::pin(async move {
            self.answers()?;
            let mut read = Vec::new();
            while let Some(piece) = body
                .reader
                .next_chunk()
                .await
                .map_err(|_| CheckProblem::NoAnswer)?
            {
                read.extend_from_slice(&piece);
            }
            if read.windows(HARMFUL.len()).any(|window| window == HARMFUL) {
                Ok(ScanAnswer::Found(text(FOUND)?))
            } else {
                Ok(ScanAnswer::Clean)
            }
        })
    }
}
