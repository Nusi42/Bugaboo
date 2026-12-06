//! The virus check in the in-memory store: one check for each stored content, by its hash.

use bb_core::document::DocumentVersion;
use bb_core::file_check::{CheckState, FileCheck, WaitingFiles};
use bb_core::files::Attachment;
use bb_core::security_log::Digest;
use bb_core::version::Version;

use super::fake::{FakeError, FakeStore, Tx};
use crate::files::FileCheckStore;

/// Writes `check` over the one of its content, or adds it.
fn put(checks: &mut Vec<FileCheck>, check: &FileCheck) {
    match checks.iter_mut().find(|known| known.hash == check.hash) {
        Some(known) => *known = check.clone(),
        None => checks.push(check.clone()),
    }
}

impl FileCheckStore for FakeStore {
    async fn virus_check_version(&self) -> Result<i64, FakeError> {
        Ok(self.read(|state| state.virus_check_version))
    }

    async fn count_virus_check_up(tx: &mut Tx, version: Version) -> Result<bool, FakeError> {
        if tx.state.virus_check_version != version.get() {
            return Ok(false);
        }
        tx.state.virus_check_version += 1;
        Ok(true)
    }

    async fn file_check_in(tx: &mut Tx, hash: Digest) -> Result<Option<FileCheck>, FakeError> {
        Ok(tx
            .state
            .file_checks
            .iter()
            .find(|check| check.hash == hash)
            .cloned())
    }

    async fn file_checks(&self, hashes: &[Digest]) -> Result<Vec<FileCheck>, FakeError> {
        Ok(self.read(|state| {
            state
                .file_checks
                .iter()
                .filter(|check| hashes.contains(&check.hash))
                .cloned()
                .collect()
        }))
    }

    async fn put_file_check(&self, check: &FileCheck) -> Result<(), FakeError> {
        let mut shared = self.lock();
        if shared
            .state
            .stored_files
            .iter()
            .any(|file| file.hash == check.hash)
        {
            put(&mut shared.state.file_checks, check);
        }
        Ok(())
    }

    async fn waiting_files(&self) -> Result<WaitingFiles, FakeError> {
        Ok(self.read(|state| {
            let waiting: Vec<_> = state
                .file_checks
                .iter()
                .filter(|check| check.state == CheckState::Waiting)
                .collect();
            let failing = waiting.iter().filter(|check| check.failing_since.is_some());
            WaitingFiles {
                count: waiting.len() as u64,
                problem: failing
                    .clone()
                    .max_by_key(|check| check.failing_since)
                    .and_then(|check| check.problem),
                failing_since: failing.filter_map(|check| check.failing_since).min(),
            }
        }))
    }

    async fn files_to_check(&self, limit: u64) -> Result<Vec<Digest>, FakeError> {
        Ok(self.read(|state| {
            let mut due: Vec<_> = state
                .stored_files
                .iter()
                .filter(|file| {
                    match state
                        .file_checks
                        .iter()
                        .find(|check| check.hash == file.hash)
                    {
                        None => true,
                        Some(check) => {
                            check.state == CheckState::Waiting
                                || (check.state == CheckState::Unchecked && check.problem.is_none())
                        }
                    }
                })
                .collect();
            due.sort_by_key(|file| (file.created_at, file.hash.as_bytes().to_vec()));
            due.into_iter()
                .take(usize::try_from(limit).unwrap_or(usize::MAX))
                .map(|file| file.hash)
                .collect()
        }))
    }

    async fn attachments_of_file(&self, hash: Digest) -> Result<Vec<Attachment>, FakeError> {
        Ok(self.read(|state| {
            let mut found: Vec<_> = state
                .attachments
                .iter()
                .filter(|attachment| attachment.file == hash)
                .cloned()
                .collect();
            found.sort_by_key(|attachment| attachment.id);
            found
        }))
    }

    async fn versions_of_file(&self, hash: Digest) -> Result<Vec<DocumentVersion>, FakeError> {
        Ok(self.read(|state| {
            let mut found: Vec<_> = state
                .document_versions
                .iter()
                .filter(|version| version.file == Some(hash))
                .cloned()
                .collect();
            found.sort_by_key(|version| version.id);
            found
        }))
    }

    async fn start_file_check(tx: &mut Tx, check: &FileCheck) -> Result<bool, FakeError> {
        if tx
            .state
            .file_checks
            .iter()
            .any(|known| known.hash == check.hash)
        {
            return Ok(false);
        }
        tx.state.file_checks.push(check.clone());
        Ok(true)
    }

    async fn hold_back_file(tx: &mut Tx, check: &FileCheck) -> Result<(), FakeError> {
        put(&mut tx.state.file_checks, check);
        Ok(())
    }

    async fn let_waiting_files_through(tx: &mut Tx) -> Result<Vec<Digest>, FakeError> {
        let mut through = Vec::new();
        for check in &mut tx.state.file_checks {
            if check.state == CheckState::Waiting {
                check.state = CheckState::Unchecked;
                check.problem = None;
                check.failing_since = None;
                through.push(check.hash);
            }
        }
        Ok(through)
    }
}
