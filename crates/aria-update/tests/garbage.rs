//! A broken checksum list, release tag, signature or key list never panics, and gives no hash,
//! release, signature or key it should not.

use aria_update::Endpoints;
use aria_update::{
    ReleaseKey, Version, installer_hash, parse_allowed_signers, release_for_tag, sha256_for,
    verify_sums,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

/// Broken input, the same on every run: a seeded xorshift, with no crate.
struct Garbage(u64);

impl Garbage {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    /// `sample` broken a few ways at once: cut short, bytes swapped for ones parsers trip on,
    /// runs repeated, and long numbers put in.
    fn mangle(&mut self, sample: &[u8]) -> Vec<u8> {
        const TRICKY: &[u8] = b"[]<>:.,=#%\\/\n\r\t \0\xff\xfe\xef\xbb\xbf9-+*";
        let mut out = sample.to_vec();
        for _ in 0..=self.below(6) {
            let len = out.len();
            match self.below(5) {
                0 => out.truncate(self.below(len + 1)),
                1 if len > 0 => {
                    let at = self.below(len);
                    out[at] = TRICKY[self.below(TRICKY.len())];
                }
                2 => {
                    let at = self.below(len + 1);
                    out.insert(at, TRICKY[self.below(TRICKY.len())]);
                }
                3 if len > 0 => {
                    let at = self.below(len);
                    let run: Vec<u8> = out[at..(at + 64).min(len)].to_vec();
                    for _ in 0..self.below(4) {
                        out.splice(at..at, run.iter().copied());
                    }
                }
                _ => {
                    let at = self.below(len + 1);
                    let digits = &b"184467440737095516159999"[..self.below(24) + 1];
                    out.splice(at..at, digits.iter().copied());
                }
            }
        }
        out
    }

    /// Bytes with no shape at all.
    fn noise(&mut self) -> Vec<u8> {
        (0..self.below(512)).map(|_| self.next() as u8).collect()
    }
}

const SUMS: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  \
    Aria-0.6.0-setup.exe\nfedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210 \
    *aria.exe\n";

#[test]
fn broken_checksum_lists_never_panic() {
    let mut g = Garbage(0x5eed_0004);
    for round in 0..4_000 {
        let bytes = if round % 4 == 0 {
            g.noise()
        } else {
            g.mangle(SUMS.as_bytes())
        };
        let text = String::from_utf8_lossy(&bytes);
        let _ = sha256_for(&text, "Aria-0.6.0-setup.exe");
        let _ = sha256_for(&text, "");
        // Whatever the strict reader takes is a whole line for exactly this installer.
        if let Ok(hash) = installer_hash(&text, &Version::new(0, 6, 0)) {
            assert_eq!(
                sha256_for(&text, "Aria-0.6.0-setup.exe"),
                Some(hash),
                "{text:?}"
            );
        }
    }
}

#[test]
fn broken_tags_never_panic_or_reach_outside_the_downloads() {
    let mut g = Garbage(0x5eed_0005);
    let endpoints = Endpoints::github();
    for _ in 0..4_000 {
        let bytes = g.mangle(b"v0.6.0");
        let tag = String::from_utf8_lossy(&bytes);
        if let Ok(release) = release_for_tag(&tag, String::new(), &endpoints) {
            for asset in [&release.installer, &release.sums, &release.signature] {
                let rest = asset
                    .url
                    .strip_prefix(endpoints.download_prefix.as_str())
                    .unwrap_or_else(|| panic!("{} left the downloads", asset.url));
                assert!(
                    !rest.contains(['?', '#', '\\']) && !rest.contains(".."),
                    "{tag:?} gave {}",
                    asset.url
                );
            }
        }
    }
}

const SIG: &str = include_str!("fixtures/sshsig/message.txt.sig");
const MESSAGE: &[u8] = include_bytes!("fixtures/sshsig/message.txt");
const KEY: &str = include_str!("fixtures/sshsig/test_key.pub");

fn fixture_key() -> ReleaseKey {
    let keys = parse_allowed_signers(&format!("aria-release {KEY}"));
    assert_eq!(keys.len(), 1, "the fixture key parses");
    keys[0]
}

fn blob() -> Vec<u8> {
    let body: String = SIG
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect();
    STANDARD
        .decode(body)
        .unwrap_or_else(|e| panic!("the fixture signature: {e}"))
}

fn armor(blob: &[u8]) -> String {
    format!(
        "-----BEGIN SSH SIGNATURE-----
{}
-----END SSH SIGNATURE-----
",
        STANDARD.encode(blob)
    )
}

#[test]
fn broken_signatures_never_panic() {
    let keys = [fixture_key()];
    assert_eq!(
        verify_sums(MESSAGE, SIG, &keys),
        Ok(()),
        "the fixture verifies"
    );
    let original = blob();
    let mut g = Garbage(0x5eed_0007);
    for round in 0..5_000 {
        let armored = match round % 3 {
            0 => String::from_utf8_lossy(&g.mangle(SIG.as_bytes())).into_owned(),
            1 => armor(&g.mangle(&original)),
            _ => armor(&g.noise()),
        };
        if armored == SIG {
            continue;
        }
        if let Ok(()) = verify_sums(MESSAGE, &armored, &keys) {
            // Only a change that leaves the signed blob as it was (spaces, line breaks) may pass.
            let body: String = armored
                .lines()
                .filter(|line| !line.trim().starts_with("-----"))
                .collect::<String>()
                .split_whitespace()
                .collect();
            assert_eq!(
                STANDARD.decode(body).ok(),
                Some(original.clone()),
                "{armored:?}"
            );
        }
    }
}

#[test]
fn huge_lengths_are_refused() {
    let keys = [fixture_key()];
    let original = blob();
    // Every place a length could be: each 4 bytes after the magic.
    for at in 6..original.len().saturating_sub(4) {
        for len in [u32::MAX, u32::MAX / 2, 0x0100_0000] {
            let mut broken = original.clone();
            broken[at..at + 4].copy_from_slice(&len.to_be_bytes());
            if broken == original {
                continue;
            }
            assert!(
                verify_sums(MESSAGE, &armor(&broken), &keys).is_err(),
                "at {at}"
            );
        }
    }
}

#[test]
fn broken_key_lists_never_panic() {
    let mut g = Garbage(0x5eed_0008);
    let line = format!("aria-release namespaces=\"aria-release\" {KEY}");
    for round in 0..4_000 {
        let bytes = if round % 4 == 0 {
            g.noise()
        } else {
            g.mangle(line.as_bytes())
        };
        for key in parse_allowed_signers(&String::from_utf8_lossy(&bytes)) {
            // A key that comes out of a broken line is still a whole Ed25519 key.
            assert_eq!(key.0.len(), 32);
        }
    }
}
