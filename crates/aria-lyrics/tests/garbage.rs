//! Broken .lrc text never panics the parser, and what it gives is in order.

use aria_lyrics::lrc;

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

const SAMPLE: &str = "[ar:Artist]\n[ti:Title]\n[offset:+500]\n[00:12.34]Hello\n\
    [01:02.003][01:30.5]<00:01.00>World <00:02.00>again\n[1:2:3]odd\n[99:59.99]last\n";

#[test]
fn broken_lrc_never_panics() {
    let mut g = Garbage(0x5eed_0001);
    for round in 0..4_000 {
        let bytes = if round % 4 == 0 {
            g.noise()
        } else {
            g.mangle(SAMPLE.as_bytes())
        };
        let text = String::from_utf8_lossy(&bytes);
        if let Some(aria_lyrics::Lyrics::Synced(lines)) = lrc::parse(&text) {
            assert!(
                lines.windows(2).all(|w| w[0].at_ms <= w[1].at_ms),
                "lines out of order for {text:?}"
            );
            for position in [0, 1, 12_340, u64::MAX] {
                let _ = lrc::current_line(&lines, position);
            }
        }
    }
}
