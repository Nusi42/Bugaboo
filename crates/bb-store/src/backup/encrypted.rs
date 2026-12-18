//! The encryption of a backup (SEC-20, ADR-0046, amendment "backups are encrypted"): the archive
//! as [`super::archive`] writes it, behind the open head that [`bb_core::backup::head`] describes.
//!
//! Every backup has a random key of its own, wrapped by the newest master key as the key of a
//! stored secret is ([`crate::envelope`]). The archive is cut into pieces of [`PIECE`] bytes, each
//! encrypted with XChaCha20-Poly1305 in the STREAM construction of the crate `aead-stream`: the
//! nonce of a piece is the random start in the head, the number of the piece and whether it is the
//! last one. So a piece that was changed, moved, doubled or left out is refused, and so is a file
//! cut off at the end of a piece. The exact bytes before the first piece are authenticated with
//! each of them.
//!
//! The encryption is a writer and a reader around the file: nothing readable is written beside it,
//! and no piece is given out before it was checked.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek as _, Write};
use std::path::Path;

use aead_stream::{DecryptorBE32, EncryptorBE32};
use bb_core::backup::head::{HEAD_FORMAT, HEAD_LIMIT, Head, MAGIC};
use bb_core::hex;
use bb_core::technical::TechnicalName;
use chacha20poly1305::aead::AeadCore;
use chacha20poly1305::aead::array::typenum::Unsigned;
use chacha20poly1305::{Key, XChaCha20Poly1305};
use jiff::Timestamp;
use zeroize::Zeroizing;

use super::{archive, io, unreadable};
use crate::envelope::{self, ContentKey, KeyUse, WrappedKey, content_key, wrap_key};
use crate::error::{SecretProblem, StoreError};
use crate::keys::{KeyRing, MasterKey, random_bytes};

/// The bytes of the archive in one piece; the last one holds fewer.
const PIECE: usize = 64 * 1024;

/// The bytes the encryption adds to a piece, which show that nobody changed it.
const TAG: usize = <<XChaCha20Poly1305 as AeadCore>::TagSize as Unsigned>::USIZE;

/// The random start of the nonce of every piece: the 24 bytes of XChaCha20-Poly1305 but the five
/// the construction fills (the number of the piece and the mark of the last one).
const NONCE_START: usize = envelope::NONCE_LENGTH - 5;

type Encryptor = EncryptorBE32<XChaCha20Poly1305>;
type Decryptor = DecryptorBE32<XChaCha20Poly1305>;

/// What a piece that does not fit its place is refused with.
fn refused_piece() -> std::io::Error {
    std::io::ErrorKind::InvalidData.into()
}

/// A writer that encrypts what goes through it. Only [`Self::finish`] writes the last piece, so
/// what a backup that stopped on the way left behind is refused when it is read.
pub(crate) struct Encrypting<W> {
    inner: W,
    stream: Encryptor,
    head: Vec<u8>,
    piece: Zeroizing<Vec<u8>>,
}

impl<W: Write> Encrypting<W> {
    /// Writes the head into `inner`, with a new key for this backup that `master` wraps.
    pub(crate) fn new(
        mut inner: W,
        master: &MasterKey,
        version: &str,
        moment: Timestamp,
    ) -> Result<Self, StoreError> {
        let key = content_key()?;
        let nonce = random_bytes::<NONCE_START>()?;
        let wrapped = wrap_key(master, KeyUse::Backup, &key)?;
        let head = Head {
            format: HEAD_FORMAT,
            version: version.to_owned(),
            moment,
            key: wrapped.key_id.as_str().to_owned(),
            wrapped_key: hex::encode(&wrapped.wrapped),
            wrapped_nonce: hex::encode(&wrapped.nonce),
            nonce: hex::encode(&nonce),
        }
        .to_bytes()
        .map_err(StoreError::BackupRefused)?;
        inner.write_all(&head).map_err(io)?;
        Ok(Self {
            inner,
            stream: Encryptor::new(&Key::from(*key), &nonce.into()),
            head,
            piece: Zeroizing::new(Vec::with_capacity(PIECE + TAG)),
        })
    }

    /// Encrypts and writes the last piece, and gives back the writer.
    pub(crate) fn finish(mut self) -> std::io::Result<W> {
        self.stream
            .encrypt_last_in_place(&self.head, &mut *self.piece)
            .map_err(|_| refused_piece())?;
        self.inner.write_all(&self.piece)?;
        Ok(self.inner)
    }
}

impl<W: Write> Write for Encrypting<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        // A full piece is written only when more follows: the last one is marked as the last.
        if self.piece.len() == PIECE && !bytes.is_empty() {
            self.stream
                .encrypt_next_in_place(&self.head, &mut *self.piece)
                .map_err(|_| refused_piece())?;
            self.inner.write_all(&self.piece)?;
            self.piece.clear();
        }
        let taken = bytes.len().min(PIECE - self.piece.len());
        self.piece.extend_from_slice(&bytes[..taken]);
        Ok(taken)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        // What is not a full piece yet waits for `finish`.
        self.inner.flush()
    }
}

/// Where the reading of an encrypted backup is.
enum Reading {
    /// More pieces follow.
    Pieces(Decryptor),
    /// The last piece was read: the archive is complete.
    Complete,
    /// A piece was refused or could not be read. Every further read fails, so nobody takes it for
    /// the end.
    Refused,
}

/// A reader that gives the archive inside an encrypted backup, each piece once it was checked. It
/// ends only after the last piece; a file that ends before it is an error.
pub(crate) struct Decrypting<R> {
    inner: R,
    stream: Reading,
    head: Vec<u8>,
    piece: Zeroizing<Vec<u8>>,
    at: usize,
}

impl<R: BufRead> Decrypting<R> {
    /// Reads and checks the next piece. Returns `false` when the last one was read before.
    fn next_piece(&mut self) -> std::io::Result<bool> {
        self.at = 0;
        self.piece.clear();
        let mut stream = match std::mem::replace(&mut self.stream, Reading::Refused) {
            Reading::Pieces(stream) => stream,
            Reading::Complete => {
                self.stream = Reading::Complete;
                return Ok(false);
            }
            Reading::Refused => return Err(refused_piece()),
        };
        (&mut self.inner)
            .take((PIECE + TAG) as u64)
            .read_to_end(&mut self.piece)?;
        let (checked, then) = if self.inner.fill_buf()?.is_empty() {
            let last = stream.decrypt_last_in_place(&self.head, &mut *self.piece);
            (last, Reading::Complete)
        } else {
            let next = stream.decrypt_next_in_place(&self.head, &mut *self.piece);
            (next, Reading::Pieces(stream))
        };
        if checked.is_err() {
            self.piece.clear();
            return Err(refused_piece());
        }
        self.stream = then;
        Ok(true)
    }
}

impl<R: BufRead> Read for Decrypting<R> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        while self.at == self.piece.len() {
            if !self.next_piece()? {
                return Ok(0);
            }
        }
        let given = into.len().min(self.piece.len() - self.at);
        into[..given].copy_from_slice(&self.piece[self.at..self.at + given]);
        self.at += given;
        Ok(given)
    }
}

/// The head of the backup that `file` is, with its exact bytes, or `None` for a backup that is not
/// encrypted, whose reader then stands at its start again.
fn read_head(file: &mut BufReader<File>) -> Result<Option<(Head, Vec<u8>)>, StoreError> {
    let mut bytes = Vec::new();
    file.take(MAGIC.len() as u64)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    if bytes != MAGIC {
        file.rewind().map_err(io)?;
        return Ok(None);
    }
    let mut length = [0_u8; size_of::<u32>()];
    file.read_exact(&mut length).map_err(|_| unreadable())?;
    bytes.extend_from_slice(&length);
    let length = u32::from_be_bytes(length);
    if length > HEAD_LIMIT {
        return Err(unreadable());
    }
    let start = bytes.len();
    file.take(length.into())
        .read_to_end(&mut bytes)
        .map_err(io)?;
    let head = Head::read(&bytes[start..]).map_err(StoreError::BackupRefused)?;
    Ok(Some((head, bytes)))
}

/// The archive inside the backup `path`, for reading: as it lies there, or decrypted with the
/// master key of `keys` that the open head names.
///
/// # Errors
/// [`StoreError::BackupKeyMissing`] with the ID of the key when `keys` does not have it or it does
/// not open this backup, [`StoreError::BackupRefused`] for a head that cannot be read.
pub(crate) fn open_archive(path: &Path, keys: &KeyRing) -> Result<Box<dyn Read>, StoreError> {
    let mut file = BufReader::new(File::open(path).map_err(io)?);
    let Some((head, bytes)) = read_head(&mut file)? else {
        return Ok(Box::new(file));
    };
    let key = key_of(&head, keys)?;
    let nonce = hex::decode::<NONCE_START>(&head.nonce).ok_or_else(unreadable)?;
    Ok(Box::new(Decrypting {
        inner: file,
        stream: Reading::Pieces(Decryptor::new(&Key::from(*key), &nonce.into())),
        head: bytes,
        piece: Zeroizing::new(Vec::with_capacity(PIECE + TAG)),
        at: 0,
    }))
}

/// The key of the backup with this head.
fn key_of(head: &Head, keys: &KeyRing) -> Result<ContentKey, StoreError> {
    let key_id = key_id(head)?;
    let wrapped = WrappedKey {
        key_id: key_id.clone(),
        wrapped: hex::decode::<{ crate::keys::KEY_LENGTH + TAG }>(&head.wrapped_key)
            .ok_or_else(unreadable)?
            .to_vec(),
        nonce: hex::decode::<{ envelope::NONCE_LENGTH }>(&head.wrapped_nonce)
            .ok_or_else(unreadable)?
            .to_vec(),
    };
    envelope::unwrap_key(keys, KeyUse::Backup, &wrapped).map_err(|error| match error {
        // Another key of the same ID, or a head somebody changed, looks the same from here.
        StoreError::Secret(SecretProblem::UnknownKey | SecretProblem::Tampered) => {
            StoreError::BackupKeyMissing(key_id)
        }
        other => other,
    })
}

fn key_id(head: &Head) -> Result<TechnicalName, StoreError> {
    TechnicalName::new(&head.key).map_err(|_| unreadable())
}

/// The ID of the master key that the backup `path` needs, as its open head says, or `None` for a
/// backup that is not encrypted. Blocking.
///
/// # Errors
/// Fails when the file cannot be read or its head is damaged.
pub fn key_needed(path: &Path) -> Result<Option<TechnicalName>, StoreError> {
    let mut file = BufReader::new(File::open(path).map_err(io)?);
    read_head(&mut file)?
        .map(|(head, _)| key_id(&head))
        .transpose()
}

/// Whether the backup `path` needs the master key `id`, as its manifest names the keys it needs
/// ([`bb_core::backup::manifest::Manifest::may_need_key`]): the one that wraps its key, and those
/// that wrap the stored secrets in its copy of the database. An encrypted backup needs the key its
/// open head names; its manifest is read with `keys` when they have that key, and when they do
/// not (or have another key of that ID), it may need any key and counts as needing `id`. Blocking.
///
/// # Errors
/// Fails when the file cannot be read, or its head or manifest is damaged.
pub fn needs_key(path: &Path, id: &TechnicalName, keys: &KeyRing) -> Result<bool, StoreError> {
    let mut file = BufReader::new(File::open(path).map_err(io)?);
    let Some((head, _)) = read_head(&mut file)? else {
        return Ok(archive::manifest_of(file)?.may_need_key(id.as_str()));
    };
    if key_id(&head)? == *id {
        return Ok(true);
    }
    match open_archive(path, keys) {
        Ok(archive) => Ok(archive::manifest_of(archive)?.may_need_key(id.as_str())),
        // Unread, it may need any key: it is named, and the administrator decides.
        Err(StoreError::BackupKeyMissing(_)) => Ok(true),
        Err(other) => Err(other),
    }
}

#[cfg(test)]
#[path = "../tests/backup_encrypted.rs"]
mod tests;
