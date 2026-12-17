//! Envelope encryption (SEC-16, SEC-20): content is encrypted with a random key of its own, and
//! that key is encrypted ("wrapped") with the newest master key, both with XChaCha20-Poly1305. The
//! one place that wraps and opens such a key: a stored secret ([`crate::secrets`]) and a backup
//! (`backup/encrypted.rs`) use it alike.
//!
//! What a key is for and the ID of the master key are part of what the wrapping authenticates, so
//! a wrapped key copied to another place, or changed, opens nothing.

use bb_core::technical::TechnicalName;
use chacha20poly1305::aead::{Aead as _, Payload};
use chacha20poly1305::{Key, KeyInit as _, XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

use crate::error::{SecretProblem, StoreError};
use crate::keys::{KEY_LENGTH, KeyRing, MasterKey, random_bytes};

/// What the wrapping of the key of a stored secret starts with.
const SECRET_KEY_LABEL: &[u8] = b"bugaboo.secret.key.v1";
/// What the wrapping of the key of a backup starts with.
const BACKUP_KEY_LABEL: &[u8] = b"bugaboo.backup.key.v1";

/// The length of the nonce of XChaCha20-Poly1305.
pub(crate) const NONCE_LENGTH: usize = 24;

/// The key that encrypts one value or one backup, wiped from memory when it is dropped.
pub(crate) type ContentKey = Zeroizing<[u8; KEY_LENGTH]>;

/// What a content key encrypts.
#[derive(Clone, Copy, Debug)]
pub(crate) enum KeyUse<'a> {
    /// The value of the stored secret of this name.
    Secret(&'a TechnicalName),
    /// A backup.
    Backup,
}

/// A content key as it is stored: encrypted with a master key.
pub(crate) struct WrappedKey {
    /// Which master key wrapped it.
    pub(crate) key_id: TechnicalName,
    /// The encrypted key.
    pub(crate) wrapped: Vec<u8>,
    /// The nonce used to wrap it.
    pub(crate) nonce: Vec<u8>,
}

/// `parts` with a zero byte between them, which no name holds: what an encryption authenticates
/// besides the data.
pub(crate) fn context(parts: &[&[u8]]) -> Vec<u8> {
    parts.join(&0)
}

fn wrapping_context(of: KeyUse<'_>, key_id: &TechnicalName) -> Vec<u8> {
    let key_id = key_id.as_str().as_bytes();
    match of {
        KeyUse::Secret(name) => context(&[SECRET_KEY_LABEL, name.as_str().as_bytes(), key_id]),
        KeyUse::Backup => context(&[BACKUP_KEY_LABEL, key_id]),
    }
}

fn tampered() -> StoreError {
    StoreError::Secret(SecretProblem::Tampered)
}

/// Encrypts `plain` with `key`.
pub(crate) fn seal(
    key: &[u8; KEY_LENGTH],
    nonce: &[u8; NONCE_LENGTH],
    aad: &[u8],
    plain: &[u8],
) -> Result<Vec<u8>, StoreError> {
    XChaCha20Poly1305::new(&Key::from(*key))
        .encrypt(&XNonce::from(*nonce), Payload { msg: plain, aad })
        .map_err(|_| tampered())
}

/// Decrypts what [`seal`] made; anything changed since is refused.
pub(crate) fn open(
    key: &[u8; KEY_LENGTH],
    nonce: &[u8],
    aad: &[u8],
    cipher: &[u8],
) -> Result<Zeroizing<Vec<u8>>, StoreError> {
    let nonce = <[u8; NONCE_LENGTH]>::try_from(nonce).map_err(|_| tampered())?;
    XChaCha20Poly1305::new(&Key::from(*key))
        .decrypt(&XNonce::from(nonce), Payload { msg: cipher, aad })
        .map(Zeroizing::new)
        .map_err(|_| tampered())
}

/// A new random content key.
pub(crate) fn content_key() -> Result<ContentKey, StoreError> {
    Ok(Zeroizing::new(random_bytes()?))
}

/// Wraps `key` with `master`.
pub(crate) fn wrap_key(
    master: &MasterKey,
    of: KeyUse<'_>,
    key: &ContentKey,
) -> Result<WrappedKey, StoreError> {
    let nonce = random_bytes::<NONCE_LENGTH>()?;
    Ok(WrappedKey {
        key_id: master.id().clone(),
        wrapped: seal(
            master.bytes(),
            &nonce,
            &wrapping_context(of, master.id()),
            key.as_slice(),
        )?,
        nonce: nonce.to_vec(),
    })
}

/// The content key that [`wrap_key`] wrapped, with the master key of `keys` that wrapped it.
pub(crate) fn unwrap_key(
    keys: &KeyRing,
    of: KeyUse<'_>,
    wrapped: &WrappedKey,
) -> Result<ContentKey, StoreError> {
    let master = keys
        .get(&wrapped.key_id)?
        .ok_or(StoreError::Secret(SecretProblem::UnknownKey))?;
    let plain = open(
        master.bytes(),
        &wrapped.nonce,
        &wrapping_context(of, &wrapped.key_id),
        &wrapped.wrapped,
    )?;
    <[u8; KEY_LENGTH]>::try_from(plain.as_slice())
        .map(Zeroizing::new)
        .map_err(|_| tampered())
}
