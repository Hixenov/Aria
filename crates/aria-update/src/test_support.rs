//! Signing as `ssh-keygen -Y sign` does, with keys made from a fixed seed, for tests here and in
//! `aria-core`. Never part of a release build.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ring::signature::{Ed25519KeyPair, KeyPair as _};
use sha2::{Digest, Sha256, Sha512};

use crate::signature::{
    BEGIN, END, KEY_TYPE, MAGIC, NAMESPACE, ReleaseKey, put_string, signed_data,
};

fn pair(seed: u8) -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[seed; 32])
        .unwrap_or_else(|e| panic!("a test key from seed {seed}: {e}"))
}

fn put(out: &mut Vec<u8>, bytes: &[u8]) {
    put_string(out, bytes).unwrap_or_else(|e| panic!("a test string: {e}"));
}

/// The public key made from `seed`.
pub fn test_key(seed: u8) -> ReleaseKey {
    let pair = pair(seed);
    let key = <[u8; 32]>::try_from(pair.public_key().as_ref())
        .unwrap_or_else(|e| panic!("an Ed25519 public key: {e}"));
    ReleaseKey(key)
}

/// `message` signed by the key from `seed` for [`NAMESPACE`] with SHA-512, armored.
pub fn sign(seed: u8, message: &[u8]) -> String {
    sign_with(seed, message, NAMESPACE, "sha512")
}

/// `message` signed for `namespace` with `hash` (`"sha256"` hashes with SHA-256, anything else
/// with SHA-512), armored as `ssh-keygen` writes it.
pub fn sign_with(seed: u8, message: &[u8], namespace: &str, hash: &str) -> String {
    let pair = pair(seed);
    let digest = if hash == "sha256" {
        Sha256::digest(message).to_vec()
    } else {
        Sha512::digest(message).to_vec()
    };
    let signed = signed_data(namespace.as_bytes(), b"", hash.as_bytes(), &digest)
        .unwrap_or_else(|e| panic!("test signed data: {e}"));
    let signature = pair.sign(&signed);

    let mut key_blob = Vec::new();
    put(&mut key_blob, KEY_TYPE);
    put(&mut key_blob, pair.public_key().as_ref());
    let mut sig_blob = Vec::new();
    put(&mut sig_blob, KEY_TYPE);
    put(&mut sig_blob, signature.as_ref());

    let mut blob = MAGIC.to_vec();
    blob.extend_from_slice(&1u32.to_be_bytes());
    for part in [
        key_blob.as_slice(),
        namespace.as_bytes(),
        b"",
        hash.as_bytes(),
        sig_blob.as_slice(),
    ] {
        put(&mut blob, part);
    }
    let body = STANDARD.encode(blob);
    let mut out = format!("{BEGIN}\n");
    for line in body.as_bytes().chunks(70) {
        out.push_str(&String::from_utf8_lossy(line));
        out.push('\n');
    }
    out.push_str(END);
    out.push('\n');
    out
}
