//! Broken M3U lists and lyric files never panic their readers.

use std::path::Path;

use aria_library::{decode_text, parse_m3u};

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

const M3U: &str = "#EXTM3U\n#EXTINF:123,Artist - Title\nmusic/a.mp3\n\
    file:///C:/x%20y.flac\n..\\b.wav\n%zz%2\nhttp://example.com/s.mp3\n";

#[test]
fn broken_m3u_never_panics() {
    let mut g = Garbage(0x5eed_0002);
    for round in 0..4_000 {
        let bytes = if round % 4 == 0 {
            g.noise()
        } else {
            g.mangle(M3U.as_bytes())
        };
        let _ = parse_m3u(&String::from_utf8_lossy(&bytes), Path::new("base"));
    }
}

#[test]
fn broken_lyric_files_never_panic() {
    let mut g = Garbage(0x5eed_0003);
    let utf16: Vec<u8> = [0xff, 0xfe]
        .into_iter()
        .chain("[00:01.00]Привет".encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    let cp1251 = b"[00:01.00]\xcf\xf0\xe8\xe2\xe5\xf2".to_vec();
    for round in 0..4_000 {
        let bytes = match round % 4 {
            0 => g.noise(),
            1 => g.mangle(&utf16),
            2 => g.mangle(&cp1251),
            _ => g.mangle("[00:01.00]plain".as_bytes()),
        };
        let _ = decode_text(&bytes);
    }
}
