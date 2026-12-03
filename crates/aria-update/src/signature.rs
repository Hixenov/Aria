//! The signature of a release's `SHA256SUMS.txt`: an OpenSSH signature (`ssh-keygen -Y sign`,
//! the SSHSIG format of OpenSSH's `PROTOCOL.sshsig`) by one of the Ed25519 keys in
//! `packaging/signing/allowed_signers`, which is built into Aria.
//!
//! Only what `ssh-keygen -Y sign -n aria-release` writes with an Ed25519 key is taken: version 1,
//! the namespace `aria-release`, SHA-512. Anything else is refused.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ring::signature::{ED25519, UnparsedPublicKey};
use sha2::{Digest, Sha512};

/// The purpose every release signature is made for (`ssh-keygen -n`).
pub const NAMESPACE: &str = "aria-release";
/// The largest `SHA256SUMS.txt.sig` Aria reads. A real one is about 300 bytes.
pub const SIG_CAP: u64 = 4 * 1024;

pub(crate) const MAGIC: &[u8] = b"SSHSIG";
pub(crate) const KEY_TYPE: &[u8] = b"ssh-ed25519";
pub(crate) const BEGIN: &str = "-----BEGIN SSH SIGNATURE-----";
pub(crate) const END: &str = "-----END SSH SIGNATURE-----";
const HASH: &[u8] = b"sha512";

/// An Ed25519 public key whose signatures Aria trusts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReleaseKey(pub [u8; 32]);

/// Why a signature was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SignatureError {
    #[error("not an SSH signature")]
    Armor,
    #[error("a malformed SSH signature")]
    Format,
    #[error("a signature made for another purpose")]
    Namespace,
    #[error("a hash algorithm Aria does not take")]
    HashAlgorithm,
    #[error("a key Aria does not trust")]
    UnknownKey,
    #[error("a signature that does not match")]
    Invalid,
}

/// The keys built into this Aria.
pub fn release_keys() -> Vec<ReleaseKey> {
    parse_allowed_signers(include_str!("../../../packaging/signing/allowed_signers"))
}

/// The Ed25519 keys of an OpenSSH allowed-signers file that may sign for [`NAMESPACE`] as the
/// principal [`NAMESPACE`] (what `sign-release.ps1` checks with `ssh-keygen -I aria-release`). A
/// line for another principal, with an option other than `namespaces`, or whose `namespaces`
/// leaves out [`NAMESPACE`] or negates anything, is skipped: Aria trusts no key it cannot fully
/// understand.
pub fn parse_allowed_signers(text: &str) -> Vec<ReleaseKey> {
    let mut keys = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(key) = allowed_line(line)
            && !keys.contains(&key)
        {
            keys.push(key);
        }
    }
    keys
}

/// The key of one allowed-signers line: `principals [options] ssh-ed25519 <base64> [comment]`.
fn allowed_line(line: &str) -> Option<ReleaseKey> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    let at = tokens
        .iter()
        .position(|token| token.as_bytes() == KEY_TYPE)?;
    // The principals come first; the options, if any, are what is between them and the type.
    let options = tokens.get(1..at)?;
    let principals = tokens.first()?;
    if !principals.split(',').any(|name| name == NAMESPACE) || !options_allow(&options.join(" ")) {
        return None;
    }
    let blob = STANDARD.decode(tokens.get(at + 1)?).ok()?;
    key_from_blob(&blob).ok()
}

/// Whether the options of a line are only `namespaces="…"` naming [`NAMESPACE`], or none.
fn options_allow(options: &str) -> bool {
    if options.is_empty() {
        return true;
    }
    let Some(rest) = options.strip_prefix("namespaces=\"") else {
        return false;
    };
    let Some(list) = rest.strip_suffix('"') else {
        return false;
    };
    !list.contains(['"', '!']) && list.split(',').any(|name| name == NAMESPACE)
}

/// The key in an SSH public key blob: `string "ssh-ed25519"`, `string key` (32 bytes).
fn key_from_blob(blob: &[u8]) -> Result<ReleaseKey, SignatureError> {
    let mut reader = Reader(blob);
    if reader.string()? != KEY_TYPE {
        return Err(SignatureError::Format);
    }
    let key = <[u8; 32]>::try_from(reader.string()?).map_err(|_| SignatureError::Format)?;
    reader.end()?;
    Ok(ReleaseKey(key))
}

/// Checks that `armored` is a signature of `sums` by one of `keys`.
pub fn verify_sums(sums: &[u8], armored: &str, keys: &[ReleaseKey]) -> Result<(), SignatureError> {
    let blob = dearmor(armored)?;
    let mut reader = Reader(&blob);
    if reader.take(MAGIC.len())? != MAGIC || reader.u32()? != 1 {
        return Err(SignatureError::Format);
    }
    let key = key_from_blob(reader.string()?)?;
    let namespace = reader.string()?;
    let reserved = reader.string()?;
    let hash = reader.string()?;
    let signature = reader.string()?;
    reader.end()?;
    if namespace != NAMESPACE.as_bytes() {
        return Err(SignatureError::Namespace);
    }
    if hash != HASH {
        return Err(SignatureError::HashAlgorithm);
    }
    let mut inner = Reader(signature);
    if inner.string()? != KEY_TYPE {
        return Err(SignatureError::Format);
    }
    let raw = inner.string()?;
    inner.end()?;
    if raw.len() != 64 {
        return Err(SignatureError::Format);
    }
    if !keys.contains(&key) {
        return Err(SignatureError::UnknownKey);
    }
    let digest = Sha512::digest(sums);
    let signed = signed_data(namespace, reserved, hash, &digest)?;
    UnparsedPublicKey::new(&ED25519, key.0)
        .verify(&signed, raw)
        .map_err(|_| SignatureError::Invalid)
}

/// What an SSHSIG signature is made over.
pub(crate) fn signed_data(
    namespace: &[u8],
    reserved: &[u8],
    hash: &[u8],
    digest: &[u8],
) -> Result<Vec<u8>, SignatureError> {
    let mut out = MAGIC.to_vec();
    for part in [namespace, reserved, hash, digest] {
        put_string(&mut out, part)?;
    }
    Ok(out)
}

/// Appends `bytes` as an SSH string: a big-endian u32 length, then the bytes.
pub(crate) fn put_string(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), SignatureError> {
    let len = u32::try_from(bytes.len()).map_err(|_| SignatureError::Format)?;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(bytes);
    Ok(())
}

/// The bytes between the `BEGIN` and `END` lines.
fn dearmor(armored: &str) -> Result<Vec<u8>, SignatureError> {
    let text = armored.trim_start_matches('\u{feff}').trim();
    let body = text
        .strip_prefix(BEGIN)
        .and_then(|rest| rest.strip_suffix(END))
        .ok_or(SignatureError::Armor)?;
    let joined: String = body.split_whitespace().collect();
    STANDARD.decode(joined).map_err(|_| SignatureError::Armor)
}

/// Reads SSH wire data, never past its end.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], SignatureError> {
        if n > self.0.len() {
            return Err(SignatureError::Format);
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }

    fn u32(&mut self) -> Result<u32, SignatureError> {
        let bytes = <[u8; 4]>::try_from(self.take(4)?).map_err(|_| SignatureError::Format)?;
        Ok(u32::from_be_bytes(bytes))
    }

    fn string(&mut self) -> Result<&'a [u8], SignatureError> {
        let len = usize::try_from(self.u32()?).map_err(|_| SignatureError::Format)?;
        self.take(len)
    }

    fn end(&self) -> Result<(), SignatureError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(SignatureError::Format)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{sign, sign_with, test_key};

    const FIXTURE_KEY: &str = include_str!("../tests/fixtures/sshsig/test_key.pub");
    const FIXTURE_MESSAGE: &[u8] = include_bytes!("../tests/fixtures/sshsig/message.txt");
    const FIXTURE_SIG: &str = include_str!("../tests/fixtures/sshsig/message.txt.sig");
    const SUMS: &[u8] = b"aaaa  Aria-1.0.0-setup.exe\n";

    fn fixture_key() -> ReleaseKey {
        let line = format!("aria-release namespaces=\"aria-release\" {FIXTURE_KEY}");
        let keys = parse_allowed_signers(&line);
        assert_eq!(keys.len(), 1, "the fixture key parses");
        keys[0]
    }

    #[test]
    fn ssh_keygen_signature_verifies() {
        assert_eq!(
            verify_sums(FIXTURE_MESSAGE, FIXTURE_SIG, &[fixture_key()]),
            Ok(())
        );
    }

    #[test]
    fn our_own_signature_verifies() {
        assert_eq!(verify_sums(SUMS, &sign(1, SUMS), &[test_key(1)]), Ok(()));
    }

    #[test]
    fn changed_sums_are_refused() {
        let mut changed = FIXTURE_MESSAGE.to_vec();
        changed[0] = b'b';
        assert_eq!(
            verify_sums(&changed, FIXTURE_SIG, &[fixture_key()]),
            Err(SignatureError::Invalid)
        );
        assert_eq!(
            verify_sums(
                b"aaaa  Aria-1.0.1-setup.exe\n",
                &sign(1, SUMS),
                &[test_key(1)]
            ),
            Err(SignatureError::Invalid)
        );
    }

    #[test]
    fn a_signature_by_another_key_is_refused() {
        assert_eq!(
            verify_sums(SUMS, &sign(1, SUMS), &[test_key(2)]),
            Err(SignatureError::UnknownKey)
        );
        assert_eq!(
            verify_sums(FIXTURE_MESSAGE, FIXTURE_SIG, &[test_key(1), test_key(2)]),
            Err(SignatureError::UnknownKey)
        );
        assert_eq!(
            verify_sums(SUMS, &sign(1, SUMS), &[]),
            Err(SignatureError::UnknownKey)
        );
    }

    #[test]
    fn another_namespace_is_refused() {
        assert_eq!(
            verify_sums(SUMS, &sign_with(1, SUMS, "file", "sha512"), &[test_key(1)]),
            Err(SignatureError::Namespace)
        );
    }

    #[test]
    fn sha256_is_refused() {
        assert_eq!(
            verify_sums(
                SUMS,
                &sign_with(1, SUMS, NAMESPACE, "sha256"),
                &[test_key(1)]
            ),
            Err(SignatureError::HashAlgorithm)
        );
    }

    #[test]
    fn crlf_files_parse() {
        let line = format!(
            "aria-release namespaces=\"aria-release\" {}",
            FIXTURE_KEY.trim()
        );
        let crlf_signers = format!("# keys\r\n{line}\r\n\r\n");
        assert_eq!(parse_allowed_signers(&crlf_signers), [fixture_key()]);
        let crlf_sig = FIXTURE_SIG.replace('\n', "\r\n");
        assert_eq!(
            verify_sums(FIXTURE_MESSAGE, &crlf_sig, &[fixture_key()]),
            Ok(())
        );
        let bom_sig = format!("\u{feff}{FIXTURE_SIG}");
        assert_eq!(
            verify_sums(FIXTURE_MESSAGE, &bom_sig, &[fixture_key()]),
            Ok(())
        );
    }

    #[test]
    fn allowed_signers_skips_other_lines() {
        let key = FIXTURE_KEY.trim();
        let text = format!(
            "# a comment\n\
             aria-release namespaces=\"file\" {key}\n\
             aria-release namespaces=\"aria-release\",valid-before=\"20300101\" {key}\n\
             aria-release cert-authority {key}\n\
             aria-release ssh-rsa AAAAB3NzaC1yc2E\n\
             aria-release namespaces=\"aria-release\" ssh-ed25519 not-base64!\n\
             aria-release namespaces=\"aria-release\" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAAQA=\n\
             ssh-ed25519 {key}\n\
             someone-else namespaces=\"aria-release\" {key}\n\
             aria-release namespaces=\"aria-release,!aria-release\" {key}\n\
             @revoked aria-release {key}\n"
        );
        assert_eq!(parse_allowed_signers(&text), []);
        let good = format!(
            "aria-release namespaces=\"aria-release\" {key}\n\
             owner,aria-release namespaces=\"file,aria-release\" {key}\n\
             aria-release {key}\n"
        );
        assert_eq!(parse_allowed_signers(&good), [fixture_key()]);
    }

    #[test]
    fn not_a_signature_is_refused() {
        let keys = [fixture_key()];
        assert_eq!(
            verify_sums(FIXTURE_MESSAGE, "", &keys),
            Err(SignatureError::Armor)
        );
        assert_eq!(
            verify_sums(FIXTURE_MESSAGE, "hello", &keys),
            Err(SignatureError::Armor)
        );
        let trailing = {
            let body: String = FIXTURE_SIG
                .lines()
                .filter(|line| !line.starts_with("-----"))
                .collect();
            let mut blob = STANDARD.decode(body).unwrap();
            blob.push(0);
            format!("{BEGIN}\n{}\n{END}\n", STANDARD.encode(blob))
        };
        assert_eq!(
            verify_sums(FIXTURE_MESSAGE, &trailing, &keys),
            Err(SignatureError::Format)
        );
    }

    #[test]
    fn the_release_keys_are_there() {
        let keys = release_keys();
        assert!(
            keys.len() >= 2,
            "the primary and the backup key are built in"
        );
        for (i, key) in keys.iter().enumerate() {
            assert!(!keys[..i].contains(key), "no key is listed twice");
            assert_ne!(*key, fixture_key(), "the test key is not a release key");
            for seed in 0..=u8::MAX {
                assert_ne!(*key, test_key(seed), "no test key is a release key");
            }
        }
    }
}
