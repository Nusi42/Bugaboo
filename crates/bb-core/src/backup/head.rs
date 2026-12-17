//! The open head of an encrypted backup (SEC-20, ADR-0046): the only part of it that anybody can
//! read. The file is
//!
//! 1. the line [`MAGIC`], which no archive that is not encrypted starts with;
//! 2. the length of the head in bytes, a big-endian number of four bytes, at most [`HEAD_LIMIT`];
//! 3. the head, the JSON of [`Head`]: the format, the version of Bugaboo, the moment, the ID of
//!    the master key, the key of the backup wrapped by that master key, and the start of the
//!    nonces of the pieces;
//! 4. the archive, encrypted in pieces (`bb-store`, `backup/encrypted.rs`).
//!
//! Nothing in the head is believed for what it says: the exact bytes of 1 to 3 are part of what
//! the encryption of every piece authenticates, so a changed head opens nothing.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::manifest::{BackupProblem, known_format};

/// What an encrypted backup starts with.
pub const MAGIC: &[u8] = b"BUGABOO ENCRYPTED BACKUP\n";

/// The most bytes a head may have: many times what one needs, and a limit on what a crafted file
/// can make a program read before any key is asked for.
pub const HEAD_LIMIT: u32 = 4096;

/// The format of an encrypted backup this program writes and reads.
pub const HEAD_FORMAT: u32 = 1;

/// The open head. Its bytes are hex digits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Head {
    /// The format of the file ([`HEAD_FORMAT`]).
    pub format: u32,
    /// The version of Bugaboo that made the backup.
    pub version: String,
    /// The moment of the copy of the database.
    pub moment: Timestamp,
    /// The ID of the master key that wrapped the key of this backup.
    pub key: String,
    /// The key of this backup, encrypted with the master key.
    pub wrapped_key: String,
    /// The nonce used to wrap the key.
    pub wrapped_nonce: String,
    /// What the nonce of every piece starts with.
    pub nonce: String,
}

impl Head {
    /// Reads the bytes of a head; a newer format is refused before anything else is looked at.
    ///
    /// # Errors
    /// [`BackupProblem::NewerFormat`] or [`BackupProblem::Unreadable`].
    pub fn read(bytes: &[u8]) -> Result<Self, BackupProblem> {
        known_format(bytes, HEAD_FORMAT)?;
        serde_json::from_slice(bytes).map_err(|_| BackupProblem::Unreadable)
    }

    /// Everything a file holds before its encrypted pieces: [`MAGIC`], the length and the head.
    ///
    /// # Errors
    /// [`BackupProblem::Unreadable`] for a head of more than [`HEAD_LIMIT`] bytes, which no head
    /// that Bugaboo makes has.
    pub fn to_bytes(&self) -> Result<Vec<u8>, BackupProblem> {
        let json = serde_json::to_vec(self).map_err(|_| BackupProblem::Unreadable)?;
        let length = u32::try_from(json.len())
            .ok()
            .filter(|length| *length <= HEAD_LIMIT)
            .ok_or(BackupProblem::Unreadable)?;
        Ok([MAGIC, &length.to_be_bytes(), &json].concat())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head() -> Head {
        Head {
            format: HEAD_FORMAT,
            version: "0.8.0".to_owned(),
            moment: Timestamp::from_second(1_767_225_600).unwrap(),
            key: "k1".to_owned(),
            wrapped_key: "00".to_owned(),
            wrapped_nonce: "01".to_owned(),
            nonce: "02".to_owned(),
        }
    }

    #[test]
    fn sec_20_a_head_reads_back_from_its_bytes() {
        let bytes = head().to_bytes().unwrap();
        let start = MAGIC.len() + size_of::<u32>();
        assert!(bytes.starts_with(MAGIC));
        let length = u32::from_be_bytes(bytes[MAGIC.len()..start].try_into().unwrap());
        assert_eq!(usize::try_from(length).unwrap(), bytes.len() - start);
        assert_eq!(Head::read(&bytes[start..]), Ok(head()));
    }

    #[test]
    fn sec_20_a_head_of_a_newer_format_or_with_more_in_it_is_refused() {
        let newer = br#"{"format":2,"something":"new"}"#;
        assert_eq!(Head::read(newer), Err(BackupProblem::NewerFormat(2)));
        let mut more = serde_json::to_value(head()).unwrap();
        more["more"] = serde_json::Value::Bool(true);
        let more = serde_json::to_vec(&more).unwrap();
        assert_eq!(Head::read(&more), Err(BackupProblem::Unreadable));
        let long = Head {
            version: "0".repeat(HEAD_LIMIT as usize),
            ..head()
        };
        assert_eq!(long.to_bytes(), Err(BackupProblem::Unreadable));
    }
}
