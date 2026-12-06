//! The user guide in `docs/guide/` (since 0.6.2): every link from one of its pages to a file of
//! this repository points at a file that is there, and every page is reached from the index.

use std::path::{Path, PathBuf};

fn guide_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/guide")
}

/// The targets of the Markdown links `](target)` in `text`.
fn link_targets(text: &str) -> Vec<&str> {
    text.split("](")
        .skip(1)
        .filter_map(|rest| rest.split(')').next())
        .collect()
}

/// The guide's Markdown pages, sorted.
fn pages() -> std::io::Result<Vec<PathBuf>> {
    let mut pages = Vec::new();
    for entry in std::fs::read_dir(guide_dir())? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "md") {
            pages.push(path);
        }
    }
    pages.sort();
    Ok(pages)
}

#[test]
fn every_local_link_in_the_guide_points_at_a_file() {
    let pages = pages().expect("the guide folder reads");
    assert!(pages.len() > 1, "the guide has pages");
    for page in &pages {
        let text = std::fs::read_to_string(page).expect("a guide page reads");
        for target in link_targets(&text) {
            if target.starts_with("http://") || target.starts_with("https://") {
                continue;
            }
            let file = target.split('#').next().unwrap_or_default();
            let path = if file.is_empty() {
                page.clone()
            } else {
                guide_dir().join(file)
            };
            assert!(
                path.is_file(),
                "{} links to {target}, which is not there",
                page.display()
            );
        }
    }
}

#[test]
fn the_index_leads_to_every_page() {
    let index = std::fs::read_to_string(guide_dir().join("README.md")).expect("the index reads");
    let linked = link_targets(&index);
    for page in pages().expect("the guide folder reads") {
        let name = page
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a page name");
        if name != "README.md" {
            assert!(linked.contains(&name), "the index has no link to {name}");
        }
    }
}
