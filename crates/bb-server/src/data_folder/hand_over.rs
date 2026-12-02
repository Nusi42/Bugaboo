//! The private files of a data folder that a person used before the service: when `service install`
//! hands the folder to the account of the service, each of them gets the access list a start gives
//! itself, the service full and the administrators reading (`file_grants`). A file made private by
//! a person's own start (the keys, the version written down) has an access list of its own with no
//! entry inherited from its folder, so the grant on the folder does not reach it, and the service
//! could not open its keys (it ended at every start and was started again).

use std::path::{Path, PathBuf};

use super::{KEYS, LOGS, SETUP_CODE_FILE, TLS, VERSION_FILE};

/// The folders whose files are private, each file with its own access list.
const PRIVATE_FOLDERS: [&str; 3] = [KEYS, TLS, LOGS];
/// The private files directly in the data folder.
const PRIVATE_FILES: [&str; 2] = [VERSION_FILE, SETUP_CODE_FILE];

/// Every private file of the data folder at `root` that is there, in a fixed order.
pub(crate) fn private_files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for folder in PRIVATE_FOLDERS {
        let Ok(entries) = std::fs::read_dir(root.join(folder)) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .map(|entry| entry.path())
            .collect();
        files.sort();
        found.extend(files);
    }
    for name in PRIVATE_FILES {
        let path = root.join(name);
        if path.is_file() {
            found.push(path);
        }
    }
    found
}

/// Windows: gives each private file of the data folder at `root` to the account `service_sid`
/// (full control) and to the administrators (reading), with nothing inherited. The account that
/// installs the service made those files and owns them, so it may set their access lists. The
/// first file it cannot set ends the install with the words of `icacls`, which name the file.
#[cfg(windows)]
pub(crate) fn give_private_files_to(root: &Path, service_sid: &str) -> Result<(), String> {
    for file in private_files(root) {
        super::restrict_to(&file, &super::file_grants(service_sid))?;
    }
    Ok(())
}
