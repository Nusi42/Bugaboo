//! The zip of a program in a release (ADR-0047, as amended on 2026-12-04): one zip for each system,
//! with the program, the notices and a short text on how to start Bugaboo and where its setup code
//! is, all in one folder `bugaboo-<release>/`.
//!
//! What a zip holds is written once here ([`entries`]); `cargo xtask release` and `release repack`
//! write it, `release check` holds a zip to it, and SEC-BUILD-PATHS searches what is inside.
//! The zip is the same bytes for the same files: every entry carries the day of the release
//! (`[workspace.metadata.release]` of `Cargo.toml`) as its time, the rights of [`entries`], Unix as
//! the system that made it (so the rights are read), and one compression, in a fixed order.

use std::fs;
use std::io::{Read as _, Write as _};
use std::path::Path;

use anyhow::Context as _;
use bb_core::data_folder::SETUP_CODE_FILE;
use bb_core::message;
use bb_core::release::RELEASE_DATE;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, System, ZipArchive, ZipWriter};

use super::folder::Platform;
use crate::steps::SERVER_BINARY;

/// The ending of the name of a zip.
pub(crate) const ZIP_END: &str = ".zip";

/// The rights of the program in a zip: everybody may run it, its owner may change it.
const PROGRAM_MODE: u32 = 0o755;
/// The rights of the texts in a zip.
const TEXT_MODE: u32 = 0o644;
/// The names of the texts in the folder of a zip.
const NOTICES: &str = "notices.txt";
const README: &str = "README.txt";
/// Where the guide to installing Bugaboo is, for the text in the zip.
const INSTALL_GUIDE: &str =
    "https://github.com/Nusi42/Bugaboo/blob/main/userDocs/install/README.md";
/// Where a person reads how to check a download, for the text in the zip.
const CHECK_A_DOWNLOAD: &str =
    "https://github.com/Nusi42/Bugaboo/blob/main/userDocs/install/verify-a-download.md";

/// What an entry of a zip holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// The program.
    Program,
    /// The licenses of the parts it is built from.
    Notices,
    /// How to start Bugaboo and where its setup code is ([`readme`]).
    Readme,
}

/// One entry of a zip: what it holds, its path in the zip and its Unix rights.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) part: Part,
    pub(crate) path: String,
    pub(crate) mode: u32,
}

/// The one folder in the zip of the release named `release`: `bugaboo-<release>`.
fn top_folder(release: &str) -> String {
    format!("{SERVER_BINARY}-{release}")
}

/// The entries of the zip for `platform` in the release named `release`, in their order, and
/// nothing else.
pub(crate) fn entries(release: &str, platform: Platform) -> [Entry; 3] {
    let top = top_folder(release);
    [
        Entry {
            part: Part::Program,
            path: format!("{top}/{}", platform.program_file()),
            mode: PROGRAM_MODE,
        },
        Entry {
            part: Part::Readme,
            path: format!("{top}/{README}"),
            mode: TEXT_MODE,
        },
        Entry {
            part: Part::Notices,
            path: format!("{top}/{NOTICES}"),
            mode: TEXT_MODE,
        },
    ]
}

/// The text in the zip for `platform`: how to start Bugaboo and where its setup code is, in plain
/// words, as the install guide and the sign-in page say it.
pub(crate) fn readme(release: &str, platform: Platform) -> String {
    let program = platform.program_file();
    let run = format!("{}{program}", platform.here);
    let top = top_folder(release);
    let title = format!("Bugaboo {release} for {}", platform.system);
    let rule = "=".repeat(title.chars().count());
    // The window says the code in this sentence's line (the message `server.setup-code`).
    let rendered = message::server_setup_code("").render();
    let setup_open = rendered.split('.').next().unwrap_or_default();
    format!(
        "{title}\n\
         {rule}\n\
         \n\
         Bugaboo is one program, {program}. It needs nothing else installed.\n\
         \n\
         Start Bugaboo\n\
         -------------\n\
         \n\
         1. Unpack this zip where Bugaboo should live. It holds one folder, {top}.\n\
         2. Open a terminal in that folder and answer the questions:\n\
         \n\
         \x20  {run} setup\n\
         \n\
         3. Start Bugaboo:\n\
         \n\
         \x20  {run} serve\n\
         \n\
         \x20  Open the address it shows in your browser. Press Ctrl+C to stop it.\n\
         \n\
         The setup code\n\
         --------------\n\
         \n\
         The first person to sign in creates the first administrator with the setup code.\n\
         \n\
         - Started in a window, Bugaboo shows the code in that window, in the line that starts\n\
         \x20 with \"{setup_open}\".\n\
         - Running as a service, Bugaboo has no window. Only then is the code in the file\n\
         \x20 {SETUP_CODE_FILE} in its data folder.\n\
         \n\
         More\n\
         ----\n\
         \n\
         - How to install Bugaboo, also as a service: {INSTALL_GUIDE}\n\
         - How to check a download before you install it: {CHECK_A_DOWNLOAD}\n\
         - {NOTICES} holds the licenses of the parts Bugaboo is built from.\n"
    )
}

/// The time every entry carries: the day of the release, at midnight.
fn release_time() -> anyhow::Result<DateTime> {
    let day = RELEASE_DATE;
    DateTime::from_date_and_time(
        u16::try_from(day.year())?,
        u8::try_from(day.month())?,
        u8::try_from(day.day())?,
        0,
        0,
        0,
    )
    .with_context(|| format!("the day of the release, {day}, cannot be the time of a zip entry"))
}

/// Writes the zip for `platform` in the release named `release` to `path`, with `program` and
/// `notices` as they are.
pub(crate) fn write(
    path: &Path,
    release: &str,
    platform: Platform,
    program: &[u8],
    notices: &[u8],
) -> anyhow::Result<()> {
    let time = release_time()?;
    let readme = readme(release, platform);
    let file =
        fs::File::create(path).with_context(|| format!("could not create {}", path.display()))?;
    let mut writer = ZipWriter::new(std::io::BufWriter::new(file));
    for entry in entries(release, platform) {
        let bytes = match entry.part {
            Part::Program => program,
            Part::Notices => notices,
            Part::Readme => readme.as_bytes(),
        };
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .last_modified_time(time)
            .system(System::Unix)
            .unix_permissions(entry.mode);
        writer
            .start_file(entry.path.as_str(), options)
            .and_then(|()| Ok(writer.write_all(bytes)?))
            .with_context(|| format!("could not write {} into {}", entry.path, path.display()))?;
    }
    writer
        .finish()
        .map_err(anyhow::Error::from)
        .and_then(|mut file| Ok(file.flush()?))
        .with_context(|| format!("could not write {}", path.display()))
}

/// One entry of a zip as it was read.
pub(crate) struct Found {
    pub(crate) path: String,
    /// Its Unix rights, when the zip names them.
    pub(crate) mode: Option<u32>,
    pub(crate) time: Option<DateTime>,
    pub(crate) bytes: Vec<u8>,
}

/// Every entry of the zip at `path`, in its order, with what it holds.
pub(crate) fn read(path: &Path) -> anyhow::Result<Vec<Found>> {
    let file =
        fs::File::open(path).with_context(|| format!("could not read {}", path.display()))?;
    let mut zip = ZipArchive::new(std::io::BufReader::new(file))
        .with_context(|| format!("{} is not a zip", path.display()))?;
    let mut found = Vec::new();
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .with_context(|| format!("could not read entry {index} of {}", path.display()))?;
        let name = entry
            .name()
            .with_context(|| format!("entry {index} of {} has no name", path.display()))?
            .into_owned();
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .with_context(|| format!("could not read {name} in {}", path.display()))?;
        found.push(Found {
            path: name,
            mode: entry.unix_mode().map(|mode| mode & 0o777),
            time: entry.last_modified(),
            bytes,
        });
    }
    Ok(found)
}

/// The bytes of `part` in the zip for `platform` of the release named `release` at `path`.
pub(crate) fn part_of(
    path: &Path,
    release: &str,
    platform: Platform,
    part: Part,
) -> anyhow::Result<Vec<u8>> {
    let wanted = entries(release, platform)
        .into_iter()
        .find(|entry| entry.part == part)
        .map(|entry| entry.path)
        .unwrap_or_default();
    read(path)?
        .into_iter()
        .find(|found| found.path == wanted)
        .map(|found| found.bytes)
        .with_context(|| format!("{} holds no {wanted}", path.display()))
}

/// What is wrong with the zip for `platform` of the release named `release` at `path`, one
/// sentence each: it cannot be read, or its entries are not exactly [`entries`] in their order,
/// with their rights and the day of the release as their time.
pub(crate) fn problems(path: &Path, release: &str, platform: Platform) -> Vec<String> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let found = match read(path) {
        Ok(found) => found,
        Err(error) => return vec![format!("{name} cannot be read: {error:#}.")],
    };
    let wanted = entries(release, platform);
    let paths: Vec<&str> = found.iter().map(|entry| entry.path.as_str()).collect();
    let wanted_paths: Vec<&str> = wanted.iter().map(|entry| entry.path.as_str()).collect();
    if paths != wanted_paths {
        return vec![format!(
            "{name} holds {}, not {}.",
            paths.join(", "),
            wanted_paths.join(", ")
        )];
    }
    let time = release_time().ok();
    let mut problems = Vec::new();
    for (entry, want) in found.iter().zip(&wanted) {
        if entry.mode != Some(want.mode) {
            problems.push(format!(
                "{name}: {} has the rights {}, not {:o}.",
                entry.path,
                entry.mode.map_or_else(
                    || "of no Unix system".to_owned(),
                    |mode| format!("{mode:o}")
                ),
                want.mode
            ));
        }
        if entry.time != time {
            problems.push(format!(
                "{name}: {} is not dated the day of the release, {RELEASE_DATE}.",
                entry.path
            ));
        }
    }
    problems
}

#[cfg(test)]
mod tests;
