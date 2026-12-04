//! `cargo xtask release repack --from <folder>` (ADR-0047, as amended): the release folder made
//! from the files of a release published with an earlier layout, which offered the programs as
//! files of their own: 0.6.0 with a signature for each file, the parts list as SPDX too, the VEX
//! statements in a file of their own and the notes as a file; 0.6.1 (and 0.6.0 made again) with
//! six files and one signature, the VEX statements in the `CycloneDX` parts list.
//!
//! Both are read by one path. The signed `SHA256SUMS` of the published release is checked against
//! the keys first, and every file taken must have its checksum in it. The programs and the notices
//! go into the zips as they are ([`folder::write_zips`]); the statements of an old VEX file are
//! put into the `CycloneDX` parts list with [`vex::with_statements`], as `cargo xtask release`
//! puts them, and a parts list that has them already is taken as it is. Nothing else is taken.
//! `cargo xtask release sign --from <folder>` then writes `SHA256SUMS` and its signature, after
//! [`refuse_other_programs`], and `cargo xtask release check --from <folder>` checks the folder.

use std::fs;
use std::path::Path;

use anyhow::{Context as _, bail};
use bb_api_words::about;
use bb_core::release::{self, CHECKSUMS_FILE, ReleaseKey, checksum_of, signature_name};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

use super::archive::{self, Part};
use super::folder::{self, PLATFORMS};
use super::{formats, vex};

/// The name of the release published in `from`: the name of its parts list, which must be one of
/// a release of `version` ([`folder::release_names`]).
pub(crate) fn release_of(from: &Path, version: &str) -> anyhow::Result<String> {
    let names = folder::release_names(version);
    names
        .iter()
        .find(|name| from.join(formats::cyclonedx_name(name)).is_file())
        .cloned()
        .with_context(|| {
            format!(
                "{} holds no parts list of the release {}: `--from` names the folder of the \
                 published files of a release of this version",
                from.display(),
                names.join(" or ")
            )
        })
}

/// A published release: its folder and the text of its signed `SHA256SUMS`.
struct Published<'a> {
    from: &'a Path,
    sums: String,
}

impl<'a> Published<'a> {
    /// The release named `release` in `from`, after its `SHA256SUMS` is found signed with one of
    /// `keys` as the list of that release.
    fn open(from: &'a Path, release: &str, keys: &[ReleaseKey]) -> anyhow::Result<Self> {
        let sums = read(from, CHECKSUMS_FILE)?;
        let signature = String::from_utf8(read(from, &signature_name(CHECKSUMS_FILE))?)
            .context("the signature of the published list is not text")?;
        let comment = release::verify(&sums, &signature, keys).map_err(|problem| {
            anyhow::anyhow!(
                "the published {CHECKSUMS_FILE} in {} is not signed with a key of the program: \
                 {problem:?}",
                from.display()
            )
        })?;
        let wanted = folder::trusted_comment(CHECKSUMS_FILE, release);
        if comment != wanted {
            bail!(
                "the published {CHECKSUMS_FILE} in {} is signed as `{comment}`, not `{wanted}`",
                from.display()
            );
        }
        Ok(Self {
            from,
            sums: String::from_utf8_lossy(&sums).into_owned(),
        })
    }

    /// Whether `bytes` are the file `name` as the signed list names it.
    fn vouches_for(&self, name: &str, bytes: &[u8]) -> bool {
        checksum_of(&self.sums, name)
            .is_some_and(|sum| sum == bb_core::hex::encode(&Sha256::digest(bytes)))
    }

    /// The bytes of the published file `name`, which the signed list must name with them.
    fn take(&self, name: &str) -> anyhow::Result<Vec<u8>> {
        let bytes = read(self.from, name)?;
        if !self.vouches_for(name, &bytes) {
            bail!(
                "{name} in {} is not the file the signed {CHECKSUMS_FILE} names",
                self.from.display()
            );
        }
        Ok(bytes)
    }
}

/// The bytes of `from/name`.
fn read(from: &Path, name: &str) -> anyhow::Result<Vec<u8>> {
    let path = from.join(name);
    fs::read(&path).with_context(|| {
        format!(
            "could not read {}: `--from` names the folder of the published files of the release",
            path.display()
        )
    })
}

/// The `CycloneDX` parts list of the release named `release`, with its VEX statements, as the text
/// of the release folder: taken as it is when no old VEX file stands beside it, else with the
/// statements of that file put in.
fn parts_list(published: &Published<'_>, release: &str) -> anyhow::Result<String> {
    let name = formats::cyclonedx_name(release);
    let bytes = published.take(&name)?;
    let old_vex = about::release_name(release, about::VEX_END);
    let (document, text) = if published.from.join(&old_vex).is_file() {
        let statements = serde_json::from_slice::<Value>(&published.take(&old_vex)?)
            .with_context(|| format!("{old_vex} is not JSON"))?
            .get("vulnerabilities")
            .and_then(Value::as_array)
            .cloned()
            .with_context(|| format!("{old_vex} holds no `vulnerabilities`"))?;
        let document = serde_json::from_slice(&bytes)
            .map(|document| vex::with_statements(document, statements))
            .with_context(|| format!("{name} is not JSON"))?;
        let text = super::to_text(&document);
        (document, text)
    } else {
        let text = String::from_utf8(bytes).with_context(|| format!("{name} is not text"))?;
        let document =
            serde_json::from_str(&text).with_context(|| format!("{name} is not JSON"))?;
        (document, text)
    };
    let mut errors = formats::cyclonedx_errors(&document)?;
    errors.extend(vex::release_problems(&document, &name));
    if !errors.is_empty() {
        bail!(
            "{name} with the VEX statements does not fit its schema:\n{}",
            errors.join("\n")
        );
    }
    Ok(text)
}

/// Makes the folder `to` of the release named `release` from the published files in `from`, whose
/// `SHA256SUMS` must be signed with one of `keys`. The folder `to` is made anew; `from` is only
/// read.
pub(crate) fn repack(
    from: &Path,
    to: &Path,
    release: &str,
    keys: &[ReleaseKey],
) -> anyhow::Result<()> {
    let published = Published::open(from, release, keys)?;
    let parts_list = parts_list(&published, release)?;
    let notices = published.take(&folder::notices_name(release))?;
    let mut programs = Vec::new();
    for platform in PLATFORMS {
        programs.push(published.take(&folder::program_name(release, platform))?);
    }
    if to.exists() {
        if fs::canonicalize(from).ok() == fs::canonicalize(to).ok() {
            bail!(
                "{} is the release folder itself: name the folder of the published files",
                from.display()
            );
        }
        fs::remove_dir_all(to).with_context(|| format!("could not clear {}", to.display()))?;
    }
    super::write_file(to, &formats::cyclonedx_name(release), &parts_list)?;
    folder::write_zips(
        to,
        release,
        |platform| {
            PLATFORMS
                .iter()
                .position(|each| *each == platform)
                .and_then(|index| programs.get(index).cloned())
                .with_context(|| format!("no program for {}", platform.word))
        },
        &notices,
    )
}

/// Refuses the folder of the release named `release` unless the program and the notices in each
/// of its zips are, byte for byte, the files that the signed `SHA256SUMS` of the release published
/// in `from` names. Such a folder holds what its release published, built from its tag, so
/// `release sign --from` signs it without the tag on the commit.
pub(crate) fn refuse_other_programs(
    from: &Path,
    folder: &Path,
    release: &str,
    keys: &[ReleaseKey],
) -> anyhow::Result<()> {
    let published = Published::open(from, release, keys)?;
    for platform in PLATFORMS {
        let zip = folder.join(folder::zip_name(release, platform));
        for (part, name) in [
            (Part::Program, folder::program_name(release, platform)),
            (Part::Notices, folder::notices_name(release)),
        ] {
            let bytes = archive::part_of(&zip, release, platform, part)?;
            if !published.vouches_for(&name, &bytes) {
                bail!(
                    "{} does not hold the {name} that the signed {CHECKSUMS_FILE} in {} names: \
                     make the folder again with `cargo xtask release repack --from {}`",
                    zip.display(),
                    from.display(),
                    from.display()
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
