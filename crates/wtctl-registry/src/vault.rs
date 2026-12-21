//! Encrypts and decrypts secret values, and looks after the key for that.
//!
//! It does not know where the encrypted values are kept.

use std::fmt::{self, Write};
use std::io;
use std::path::{Path, PathBuf};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use wtctl_platform::{read_private_file, write_private_file};

const KEY_SIZE: usize = 32;

/// So many random bytes that no two values ever get the same ones. If two did, one
/// could be worked out from the other.
const NONCE_SIZE: usize = 24;

pub(crate) struct Vault {
    cipher: XChaCha20Poly1305,
}

/// A value in encrypted form, after its nonce.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Sealed(Vec<u8>);

/// Where a value is kept. It can be decrypted only there: otherwise, somebody who can
/// write to the database could put one value in the place of another without the key.
pub(crate) struct Place(Vec<u8>);

/// How the vault came by its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyOrigin {
    Found,
    /// There was none. What was encrypted before can no longer be decrypted.
    Made,
}

#[derive(Debug, thiserror::Error)]
#[error("cannot use the key of the vault, {}: {reason}", path.display())]
pub struct KeyError {
    pub path: PathBuf,
    pub reason: KeyProblem,
}

#[derive(Debug, thiserror::Error)]
pub enum KeyProblem {
    #[error(transparent)]
    File(#[from] io::Error),
    /// It may be what is left of a key that is still somewhere else.
    #[error(
        "it does not hold a key; put the right one back, or delete the file, and the server makes \
         a new one, with which it cannot read the secrets it has"
    )]
    NotAKey,
    #[error("the system gave no random bytes: {0}")]
    NoRandomBytes(#[from] getrandom::Error),
}

/// Why a value was not encrypted.
#[derive(Debug, thiserror::Error)]
pub enum SealError {
    #[error("the system gave no random bytes: {0}")]
    NoRandomBytes(#[from] getrandom::Error),
    #[error("a value is too long to be encrypted")]
    TooLong,
}

impl Vault {
    /// Reads the key at `path`, or makes one when there is no file. A file that
    /// holds something else is left alone.
    pub(crate) fn load(path: &Path) -> Result<(Self, KeyOrigin), KeyError> {
        read_or_make(path).map_err(|reason| KeyError {
            path: path.to_owned(),
            reason,
        })
    }

    fn new(key: [u8; KEY_SIZE]) -> Self {
        Self {
            cipher: XChaCha20Poly1305::new(&Key::from(key)),
        }
    }

    pub(crate) fn seal(&self, value: &str, place: &Place) -> Result<Sealed, SealError> {
        let mut nonce = [0; NONCE_SIZE];
        getrandom::fill(&mut nonce)?;
        let payload = Payload {
            msg: value.as_bytes(),
            aad: &place.0,
        };
        let encrypted = self.cipher.encrypt(&XNonce::from(nonce), payload);
        let encrypted = encrypted.map_err(|_| SealError::TooLong)?;
        Ok(Sealed([&nonce[..], &encrypted].concat()))
    }

    /// There is nothing to return when the value was encrypted with another key or for
    /// another place, or when it was changed since.
    pub(crate) fn unseal(&self, sealed: &Sealed, place: &Place) -> Option<String> {
        let (nonce, encrypted) = sealed.0.split_first_chunk::<NONCE_SIZE>()?;
        let payload = Payload {
            msg: encrypted,
            aad: &place.0,
        };
        let value = self.cipher.decrypt(&XNonce::from(*nonce), payload).ok()?;
        String::from_utf8(value).ok()
    }
}

/// So that nobody prints the key by accident.
impl fmt::Debug for Vault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Vault").finish_non_exhaustive()
    }
}

impl Place {
    /// `parts` are the name of the table and the key of the row.
    pub(crate) fn new(parts: &[&str]) -> Self {
        // With its length before it, no part can pass for the end of another.
        let parts = parts.iter().flat_map(|part| {
            let length = (part.len() as u64).to_le_bytes();
            length.into_iter().chain(part.bytes())
        });
        Self(parts.collect())
    }
}

impl Sealed {
    pub(crate) const fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

fn read_or_make(path: &Path) -> Result<(Vault, KeyOrigin), KeyProblem> {
    match read_private_file(path) {
        Ok(text) => {
            let key = parse(&text).ok_or(KeyProblem::NotAKey)?;
            Ok((Vault::new(key), KeyOrigin::Found))
        }
        // A link that leads nowhere is not a missing key. The volume with the key may
        // only not be there yet, and a new key would take the place of the link.
        Err(error) if error.kind() == io::ErrorKind::NotFound && !path.is_symlink() => {
            let mut key = [0; KEY_SIZE];
            getrandom::fill(&mut key)?;
            write_private_file(path, written(&key).as_bytes())?;
            Ok((Vault::new(key), KeyOrigin::Made))
        }
        Err(error) => Err(error.into()),
    }
}

/// The key in hexadecimal digits, so that a person can copy it.
fn written(key: &[u8; KEY_SIZE]) -> String {
    let mut text = String::with_capacity(2 * KEY_SIZE + 1);
    for byte in key {
        // Writing to a text cannot fail.
        let _ = write!(text, "{byte:02x}");
    }
    text.push('\n');
    text
}

fn parse(text: &[u8]) -> Option<[u8; KEY_SIZE]> {
    let digits = text.strip_suffix(b"\n").unwrap_or(text);
    let (pairs, rest) = digits.as_chunks::<2>();
    if pairs.len() != KEY_SIZE || !rest.is_empty() {
        return None;
    }
    let digit = |digit: u8| char::from(digit).to_digit(16);
    let mut key = [0; KEY_SIZE];
    for (byte, [high, low]) in key.iter_mut().zip(pairs) {
        *byte = u8::try_from(digit(*high)? * 16 + digit(*low)?).ok()?;
    }
    Some(key)
}

#[cfg(test)]
mod tests {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    #[test]
    fn only_the_same_key_opens_an_unchanged_value_in_its_place() {
        let vault = Vault::new([1; KEY_SIZE]);
        let place = Place::new(&["table", "ab", "c"]);
        let sealed = vault.seal("grüße", &place).unwrap();
        assert_eq!(vault.unseal(&sealed, &place).as_deref(), Some("grüße"));
        // Otherwise, somebody could see that two values are the same.
        assert_ne!(vault.seal("grüße", &place).unwrap(), sealed);

        assert_eq!(Vault::new([2; KEY_SIZE]).unseal(&sealed, &place), None);
        for other in [["table", "ab", "d"], ["table", "a", "bc"]] {
            assert_eq!(vault.unseal(&sealed, &Place::new(&other)), None);
        }
        for i in [0, NONCE_SIZE, sealed.0.len() - 1] {
            let mut changed = sealed.0.clone();
            changed[i] ^= 1;
            assert_eq!(vault.unseal(&Sealed(changed), &place), None, "{i}");
        }
        for length in [0, NONCE_SIZE, sealed.0.len() - 1] {
            let cut = Sealed(sealed.0[..length].to_owned());
            assert_eq!(vault.unseal(&cut, &place), None, "{length}");
        }
    }

    #[test]
    fn a_key_is_made_once_and_closed_to_others() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.key");
        let mode = || fs::metadata(&path).unwrap().permissions().mode() & 0o777;

        let (vault, origin) = Vault::load(&path).unwrap();
        assert_eq!((origin, mode()), (KeyOrigin::Made, 0o600));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        let place = Place::new(&["table", "a"]);
        let sealed = vault.seal("a", &place).unwrap();

        fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();
        let (vault, origin) = Vault::load(&path).unwrap();
        assert_eq!((origin, mode()), (KeyOrigin::Found, 0o600));
        assert_eq!(vault.unseal(&sealed, &place).as_deref(), Some("a"));

        // It is closed to others already, and may be where nothing can be changed.
        fs::set_permissions(&path, Permissions::from_mode(0o400)).unwrap();
        Vault::load(&path).unwrap();
        assert_eq!(mode(), 0o400);
    }

    #[test]
    fn a_file_that_cannot_be_used_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.key");
        let key = "0f".repeat(KEY_SIZE);
        for text in ["", &key[1..], &format!("{key}0"), &key.replace('f', "g")] {
            fs::write(&path, text).unwrap();
            let error = Vault::load(&path).unwrap_err();
            assert!(matches!(error.reason, KeyProblem::NotAKey), "{text}");
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }

        // The key can be on a volume that is not there yet.
        fs::remove_file(&path).unwrap();
        symlink(dir.path().join("elsewhere"), &path).unwrap();
        let error = Vault::load(&path).unwrap_err();
        assert!(matches!(error.reason, KeyProblem::File(_)), "{error}");
        assert!(path.is_symlink());

        // Nobody can read a folder as a file, not even root.
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        let error = Vault::load(&path).unwrap_err();
        assert!(matches!(error.reason, KeyProblem::File(_)), "{error}");
        assert!(path.is_dir());
    }
}
