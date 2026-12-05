//! File adapter: content-addressed storage, type checks, previews (ADR-0032) and the client of the
//! virus scanner (ADR-0052).
//!
//! [`DiskFiles`] keeps the bytes of files in the `files/` folder of the data folder: uploads are
//! put together part by part, a finished file is stored once under the SHA-256 of its content,
//! and the real type of a file is read from its content ([`sniff`]), never from its name. A preview
//! is made by the program itself in a child process with limits ([`preview`]), so a crafted file
//! can crash the child and nothing else. The adapter implements the port `FileStore` of `bb-app`;
//! a second adapter (S3-compatible storage, ATT-06) can come later. [`ClamdScanner`] implements the
//! port `VirusScanner`: Bugaboo's own client of the ClamAV daemon.

#![forbid(unsafe_code)]

mod disk;
mod exports;
#[cfg(any(test, feature = "testing"))]
pub mod fixtures;
pub mod preview;
mod scan;
mod sniff;

pub use disk::{DiskFiles, stored_paths};
pub use exports::DiskExports;
pub use preview::{PreviewCommand, PreviewRefusal};
pub use scan::ClamdScanner;
pub use sniff::sniff;

/// The folder of the data folder in which the files live. The server never serves it directly: a
/// file is only sent through a signed link (ADR-0032, ATT-02).
pub const FILES_FOLDER: &str = "files";

/// The folder of the data folder in which the files of *Download my data* wait for their download
/// (ADR-0044, decision 2): only the account of the server may open it, and a file is only sent
/// through a signed link.
pub const EXPORTS_FOLDER: &str = "exports";

/// Makes the new name of a file durable after a rename: on Unix the name holds after a crash only
/// once its folder is synced too. Elsewhere the file system keeps the name with the file.
pub(crate) fn sync_folder_of(file: &std::path::Path) -> std::io::Result<()> {
    match file.parent() {
        Some(folder) if cfg!(unix) => std::fs::File::open(folder)?.sync_all(),
        _ => Ok(()),
    }
}
