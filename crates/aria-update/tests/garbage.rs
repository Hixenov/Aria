//! A broken checksum list or release tag never panics, and gives no hash or release it should
//! not.

use aria_update::Endpoints;
use aria_update::{release_for_tag, sha256_for};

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
            for asset in [&release.installer, &release.sums] {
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
