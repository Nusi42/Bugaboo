//! The port of the virus check (ATT-05, ADR-0052): what the check of stored files needs from the
//! database. The state belongs to the stored content, by its hash; a content without a row was
//! stored before the check was ever on and counts as *Unchecked*.
//!
//! Like the other ports, reads take `&self` and **writes** are associated functions that run inside
//! `record_change`, so a change and its domain event are committed together (ARCH-EVENTS). The
//! answers of the scanner that tell nobody (clean, a try that failed) are bookkeeping of the job,
//! as the state of a preview is, and are written on their own.

use std::future::Future;

use bb_core::document::DocumentVersion;
use bb_core::file_check::{FileCheck, WaitingFiles};
use bb_core::files::Attachment;
use bb_core::security_log::Digest;
use bb_core::version::Version;

use super::store::AttachmentStore;
use crate::store_macros::{queries, reads, writes};

/// What the virus check needs from the database.
pub trait FileCheckStore: AttachmentStore + 'static {
    queries! {
        /// The check of a stored content; none for content stored before the check was ever on.
        fn file_check(hash: Digest) -> Option<FileCheck> = file_check_in;
    }

    reads! {
        /// The version of the virus check: `0` until it is changed the first time.
        fn virus_check_version() -> i64;
        /// The checks of these contents that have a row.
        fn file_checks(hashes: &[Digest]) -> Vec<FileCheck>;
        /// Writes the check of a content, whatever it was before: an answer of the scanner that
        /// tells nobody, or a try that gave no answer that counts.
        fn put_file_check(check: &FileCheck) -> ();
        /// How many contents wait for their check, and why the tries fail, if they do.
        fn waiting_files() -> WaitingFiles;
        /// Stored contents the round of the stored files checks, at most `limit`, the oldest first:
        /// the unchecked ones (with no row, or let through) whose last try did not fail for the
        /// file itself, and the ones that wait.
        fn files_to_check(limit: u64) -> Vec<Digest>;
        /// The attachments of a content, the ones in the trash too.
        fn attachments_of_file(hash: Digest) -> Vec<Attachment>;
        /// The versions of documents whose file is this content, the ones in the trash too.
        fn versions_of_file(hash: Digest) -> Vec<DocumentVersion>;
    }

    writes! {
        /// Starts the check of content that has none: it waits. Content that has a check keeps it
        /// (a second upload of held-back content is held back at once). Says whether it started.
        fn start_file_check(check: &FileCheck) -> bool;
        /// Writes the check of a content inside a change: the content is held back, and the events
        /// that tell of it are written with it.
        fn hold_back_file(check: &FileCheck) -> ();
        /// Counts the version of the virus check up, after its value was written, and says whether
        /// it was still at `version`.
        fn count_virus_check_up(version: Version) -> bool;
        /// Lets every file that waits for its check through, unchecked, when the check is switched
        /// off; says which contents went through.
        fn let_waiting_files_through() -> Vec<Digest>;
    }
}
