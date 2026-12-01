//! Reading lyrics text: LRC (`[mm:ss.xx]` before each line) when it has time tags, plain text
//! otherwise.

use crate::{Lyrics, SyncedLine};

/// The most times one line is shown at: a text that repeats a line thousands of times (a
/// broken or hostile file, or an entry on LRCLIB) must not grow without end.
pub const MAX_TAGS_PER_LINE: usize = 64;
/// The most lines kept, and the most text, in bytes, all lines hold together.
pub const MAX_LINES: usize = 5_000;
pub const MAX_TEXT: usize = 2 * 1024 * 1024;
/// How far after `<` a word timing's `>` may be.
const WORD_TAG_MAX: usize = 12;

/// The lyrics in `text`, synced when at least one line has a time tag. Blank text is `None`.
///
/// - A line may carry several tags (`[00:12.00][01:30.00]Chorus`) and is then shown at each.
/// - `[offset:+500]` moves every line 500 ms earlier, as the LRC format says.
/// - Other `[key:value]` lines (`[ar:…]`, `[ti:…]`, `[length:…]`) are left out.
/// - Word timings inside a line (`<00:12.50>`) are dropped.
/// - Lines without a tag in a synced text are left out, except those before the first tagged
///   line, which show at 0.
pub fn parse(text: &str) -> Option<Lyrics> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut offset_ms: i64 = 0;
    let mut tagged: Vec<(u64, String)> = Vec::new();
    let mut before: Vec<String> = Vec::new();
    let mut plain: Vec<&str> = Vec::new();
    let mut text_bytes = 0usize;
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        let (times, rest, meta) = tags(line);
        if meta.is_none() {
            plain.push(line);
        }
        if let Some((key, value)) = meta {
            if key.eq_ignore_ascii_case("offset")
                && let Ok(value) = value.trim().parse::<i64>()
            {
                offset_ms = value;
            }
            continue;
        }
        if times.is_empty() {
            if tagged.is_empty() && !line.trim().is_empty() {
                before.push(strip_words(line));
            }
            continue;
        }
        let words = strip_words(rest);
        for at in times {
            if tagged.len() >= MAX_LINES || text_bytes + words.len() > MAX_TEXT {
                break;
            }
            text_bytes += words.len();
            tagged.push((at, words.clone()));
        }
    }
    if tagged.is_empty() {
        let joined = plain.join("\n");
        let trimmed = joined.trim();
        return (!trimmed.is_empty()).then(|| Lyrics::Plain(trimmed.to_owned()));
    }
    tagged.sort_by_key(|(at, _)| *at);
    let mut lines: Vec<SyncedLine> = before
        .into_iter()
        .map(|text| SyncedLine { at_ms: 0, text })
        .collect();
    for (at, text) in tagged {
        let at = i64::try_from(at)
            .unwrap_or(i64::MAX)
            .saturating_sub(offset_ms);
        lines.push(SyncedLine {
            at_ms: u64::try_from(at).unwrap_or(0),
            text,
        });
    }
    // Trailing blank lines say nothing.
    while lines.last().is_some_and(|line| line.text.trim().is_empty()) {
        lines.pop();
    }
    if lines.iter().all(|line| line.text.trim().is_empty()) {
        return None;
    }
    Some(Lyrics::Synced(lines))
}

/// The time tags at the start of `line`, in milliseconds, what follows them, and a metadata
/// tag (`[key:value]`) when the line is one.
fn tags(line: &str) -> (Vec<u64>, &str, Option<(&str, &str)>) {
    let mut rest = line.trim_start();
    let mut times = Vec::new();
    while let Some(inner) = rest.strip_prefix('[') {
        let Some(end) = inner.find(']') else {
            break;
        };
        let tag = &inner[..end];
        match time(tag) {
            Some(_) if times.len() >= MAX_TAGS_PER_LINE => {}
            Some(ms) => times.push(ms),
            None if times.is_empty() => {
                let meta = tag.split_once(':');
                let is_meta = meta.is_some_and(|(key, _)| {
                    !key.is_empty() && key.chars().all(|c| c.is_ascii_alphabetic())
                });
                return (times, rest, if is_meta { meta } else { None });
            }
            None => break,
        }
        rest = inner[end + 1..].trim_start();
    }
    (times, rest, None)
}

/// A time tag's value, `mm:ss`, `mm:ss.x`, `mm:ss.xx` or `mm:ss.xxx`, in milliseconds.
fn time(tag: &str) -> Option<u64> {
    let (minutes, seconds) = tag.trim().split_once(':')?;
    if minutes.is_empty() || !minutes.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (whole, fraction) = match seconds.split_once(['.', ':']) {
        Some((whole, fraction)) => (whole, fraction),
        None => (seconds, ""),
    };
    if whole.is_empty()
        || whole.len() > 2
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || fraction.len() > 3
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let minutes: u64 = minutes.parse().ok()?;
    let whole: u64 = whole.parse().ok()?;
    if whole >= 60 {
        return None;
    }
    let fraction_ms = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u64>().ok()? * 100,
        2 => fraction.parse::<u64>().ok()? * 10,
        _ => fraction.parse::<u64>().ok()?,
    };
    minutes
        .checked_mul(60_000)?
        .checked_add(whole * 1000)?
        .checked_add(fraction_ms)
}

/// `line` without word timings (`<mm:ss.xx>`), trimmed.
fn strip_words(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        // A word timing is short: looking further would make a line of `<` quadratic.
        let close = after.bytes().take(WORD_TAG_MAX + 1).position(|b| b == b'>');
        match close {
            Some(end) if time(&after[..end]).is_some() => {
                out.push_str(&rest[..start]);
                rest = &after[end + 1..];
            }
            _ => {
                out.push_str(&rest[..=start]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The line showing at `position_ms`: the last that has started, or `None` before the first.
pub fn current_line(lines: &[SyncedLine], position_ms: u64) -> Option<usize> {
    let after = lines.partition_point(|line| line.at_ms <= position_ms);
    after.checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flood_of_tags_stays_small() {
        // A line shown at 200 times keeps the first few dozen.
        let lines = synced(&format!("{}x", "[0:01]".repeat(200)));
        assert_eq!(lines.len(), MAX_TAGS_PER_LINE);
        // Long lines shown many times are held to a total size.
        let line = format!(
            "{}{}
",
            "[0:02]".repeat(64),
            "y".repeat(50_000)
        );
        let lines = synced(&line.repeat(20));
        let total: usize = lines.iter().map(|l| l.text.len()).sum();
        assert!(total <= MAX_TEXT, "{total}");
        assert!(lines.len() <= MAX_LINES);
    }

    #[test]
    fn many_open_brackets_are_quick() {
        let start = std::time::Instant::now();
        let text = strip_words(&"<".repeat(300_000));
        assert_eq!(text.len(), 300_000);
        assert!(
            start.elapsed() < std::time::Duration::from_secs(1),
            "{:?}",
            start.elapsed()
        );
    }

    fn synced(text: &str) -> Vec<SyncedLine> {
        match parse(text) {
            Some(Lyrics::Synced(lines)) => lines,
            other => panic!("expected synced lyrics, got {other:?}"),
        }
    }

    fn line(at_ms: u64, text: &str) -> SyncedLine {
        SyncedLine {
            at_ms,
            text: text.to_owned(),
        }
    }

    #[test]
    fn time_tags_of_every_precision() {
        assert_eq!(time("00:12"), Some(12_000));
        assert_eq!(time("01:02.5"), Some(62_500));
        assert_eq!(time("01:02.50"), Some(62_500));
        assert_eq!(time("01:02.505"), Some(62_505));
        assert_eq!(time("100:00.00"), Some(6_000_000));
        assert_eq!(time("00:61.00"), None);
        assert_eq!(time("ar:Someone"), None);
        assert_eq!(time("00:1x"), None);
        assert_eq!(time(":12"), None);
    }

    #[test]
    fn an_lrc_text_is_synced_and_sorted() {
        let lines =
            synced("[ar:Band]\n[ti:Song]\n[00:12.00]First\n[00:05.50]Zero\n\n[00:20.00]Second\n");
        assert_eq!(
            lines,
            vec![
                line(5_500, "Zero"),
                line(12_000, "First"),
                line(20_000, "Second")
            ]
        );
    }

    #[test]
    fn a_line_with_several_tags_shows_at_each() {
        let lines = synced("[00:10.00][00:40.00]Chorus\n[00:20.00]Verse");
        assert_eq!(
            lines,
            vec![
                line(10_000, "Chorus"),
                line(20_000, "Verse"),
                line(40_000, "Chorus")
            ]
        );
    }

    #[test]
    fn the_offset_moves_lines_earlier_and_never_below_zero() {
        let lines = synced("[offset:+500]\n[00:00.20]A\n[00:02.00]B");
        assert_eq!(lines, vec![line(0, "A"), line(1_500, "B")]);
        let lines = synced("[offset:-250]\n[00:01.00]A");
        assert_eq!(lines, vec![line(1_250, "A")]);
    }

    #[test]
    fn word_timings_are_dropped() {
        let lines = synced("[00:01.00]<00:01.00>Hello <00:01.50>world <not a time>");
        assert_eq!(lines, vec![line(1_000, "Hello world <not a time>")]);
    }

    #[test]
    fn untagged_lines_before_the_first_show_at_zero_and_later_ones_are_dropped() {
        let lines = synced("Intro words\n[00:03.00]Sung\nstray\n[00:06.00]More");
        assert_eq!(
            lines,
            vec![
                line(0, "Intro words"),
                line(3_000, "Sung"),
                line(6_000, "More")
            ]
        );
    }

    #[test]
    fn blank_tagged_lines_stay_as_pauses_but_not_at_the_end() {
        let lines = synced("[00:01.00]A\n[00:05.00]\n[00:09.00]B\n[00:12.00]\n");
        assert_eq!(
            lines,
            vec![line(1_000, "A"), line(5_000, ""), line(9_000, "B")]
        );
    }

    #[test]
    fn text_without_tags_is_plain_and_trimmed() {
        assert_eq!(
            parse("\u{feff}\n  First line\r\nSecond line\n\n"),
            Some(Lyrics::Plain("First line\nSecond line".to_owned()))
        );
    }

    #[test]
    fn blank_text_is_nothing() {
        assert_eq!(parse(""), None);
        assert_eq!(parse(" \n\t\n"), None);
        assert_eq!(parse("[ar:Band]\n[00:01.00]\n"), None);
    }

    #[test]
    fn a_bracket_that_is_not_a_tag_is_text() {
        assert_eq!(
            parse("[Chorus]\nla la"),
            Some(Lyrics::Plain("[Chorus]\nla la".to_owned()))
        );
    }

    #[test]
    fn spaces_between_tags_and_metadata_in_plain_text() {
        let lines = synced("[00:01.00] [00:02.00]Twice");
        assert_eq!(lines, vec![line(1_000, "Twice"), line(2_000, "Twice")]);
        assert_eq!(
            parse("[ar:Band]\n[ti:Song]\nJust words"),
            Some(Lyrics::Plain("Just words".to_owned()))
        );
    }

    #[test]
    fn the_current_line_is_the_last_one_started() {
        let lines = vec![line(1_000, "A"), line(5_000, "B"), line(9_000, "C")];
        assert_eq!(current_line(&lines, 0), None);
        assert_eq!(current_line(&lines, 1_000), Some(0));
        assert_eq!(current_line(&lines, 8_999), Some(1));
        assert_eq!(current_line(&lines, 60_000), Some(2));
        assert_eq!(current_line(&[], 5), None);
    }
}
