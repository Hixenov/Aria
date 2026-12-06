//! The user guide in `docs/guide/` (since 0.6.2) and its Russian translation in
//! `docs/guide/ru/` (since 0.6.3): every link from one of their pages to a file of this
//! repository points at a file that is there, and at a heading that is there, every page is
//! reached from its index, and the translation has every page of the English guide.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn guide_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/guide")
}

/// The English guide and its translations.
fn guides() -> [PathBuf; 2] {
    [guide_dir(), guide_dir().join("ru")]
}

/// The targets of the Markdown links `](target)` in `text`.
fn link_targets(text: &str) -> Vec<&str> {
    text.split("](")
        .skip(1)
        .filter_map(|rest| rest.split(')').next())
        .collect()
}

/// The anchor GitHub gives a heading: lower case, punctuation dropped, spaces as hyphens.
fn anchor(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// The anchors of the headings of a Markdown text, outside code blocks.
fn anchors(text: &str) -> BTreeSet<String> {
    let mut in_code = false;
    let mut anchors = BTreeSet::new();
    for line in text.lines() {
        if line.starts_with("```") {
            in_code = !in_code;
        } else if !in_code && line.starts_with('#') {
            anchors.insert(anchor(line.trim_start_matches('#')));
        }
    }
    anchors
}

/// The Markdown pages of `dir`, sorted.
fn pages(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut pages = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "md") {
            pages.push(path);
        }
    }
    pages.sort();
    Ok(pages)
}

/// The file names of the pages of `dir`.
fn page_names(dir: &Path) -> std::io::Result<BTreeSet<String>> {
    Ok(pages(dir)?
        .iter()
        .filter_map(|page| page.file_name()?.to_str().map(str::to_owned))
        .collect())
}

#[test]
fn the_anchor_of_a_heading_is_githubs() {
    assert_eq!(anchor(" Media keys"), "media-keys");
    assert_eq!(
        anchor("Exclusive mode and what bit-perfect means here"),
        "exclusive-mode-and-what-bit-perfect-means-here"
    );
    assert_eq!(
        anchor(" Если Spotify не работает"),
        "если-spotify-не-работает"
    );
    assert_eq!(
        anchor(" Install Aria, step 1: `aria.exe`"),
        "install-aria-step-1-ariaexe"
    );
}

#[test]
fn every_local_link_in_the_guide_points_at_a_file_and_heading() {
    for guide in guides() {
        let pages = pages(&guide).expect("the guide folder reads");
        assert!(pages.len() > 1, "{} has pages", guide.display());
        for page in &pages {
            let text = std::fs::read_to_string(page).expect("a guide page reads");
            for target in link_targets(&text) {
                if target.starts_with("http://") || target.starts_with("https://") {
                    continue;
                }
                let (file, heading) = target.split_once('#').unwrap_or((target, ""));
                let path = if file.is_empty() {
                    page.clone()
                } else {
                    page.parent().expect("a page is in a folder").join(file)
                };
                assert!(
                    path.is_file(),
                    "{} links to {target}, which is not there",
                    page.display()
                );
                if !heading.is_empty() {
                    let linked = std::fs::read_to_string(&path).expect("a linked page reads");
                    assert!(
                        anchors(&linked).contains(heading),
                        "{} links to {target}, a heading that is not there",
                        page.display()
                    );
                }
            }
        }
    }
}

#[test]
fn the_index_leads_to_every_page() {
    for guide in guides() {
        let index = std::fs::read_to_string(guide.join("README.md")).expect("the index reads");
        let linked = link_targets(&index);
        for name in page_names(&guide).expect("the guide folder reads") {
            if name != "README.md" {
                assert!(
                    linked.contains(&name.as_str()),
                    "{} has no link to {name}",
                    guide.display()
                );
            }
        }
    }
}

#[test]
fn the_russian_guide_has_every_page_and_the_indexes_link_each_other() {
    let [english, russian] = guides();
    assert_eq!(
        page_names(&russian).expect("the Russian guide reads"),
        page_names(&english).expect("the English guide reads")
    );
    let index = std::fs::read_to_string(english.join("README.md")).expect("the index reads");
    assert!(link_targets(&index).contains(&"ru/README.md"));
    let index = std::fs::read_to_string(russian.join("README.md")).expect("the index reads");
    assert!(link_targets(&index).contains(&"../README.md"));
}
