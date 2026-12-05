//! G08: every third-party fixture is attributed in `fixtures/THIRD-PARTY.md`.
//!
//! Note format: prose, then entries. An entry is a `## <name>` heading followed by bullets
//! `- **Files:** `a`, `dir/b.*``, `- **Source:** ...`, `- **Author:** ...`, `- **Licence:** ...`.
//! `Files` paths are backticked, relative to the note's directory; `*` is allowed in the last
//! segment only. Source, Author and Licence are required and non-empty; other keys are ignored.

use std::fs;
use std::path::{Path, PathBuf};

struct Entry {
    name: String,
    files: Vec<String>,
    source: String,
    author: String,
    licence: String,
}

fn parse(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("## ") {
            out.push(Entry {
                name: name.trim().to_string(),
                files: vec![],
                source: String::new(),
                author: String::new(),
                licence: String::new(),
            });
            continue;
        }
        let Some(e) = out.last_mut() else { continue };
        let Some(rest) = line.trim_start().strip_prefix("- **") else { continue };
        let Some((key, val)) = rest.split_once(":**") else { continue };
        let val = val.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "files" => {
                let mut parts = val.split('`');
                parts.next();
                while let Some(p) = parts.next() {
                    if !p.trim().is_empty() {
                        e.files.push(p.trim().to_string());
                    }
                    parts.next();
                }
            }
            "source" => e.source = val.to_string(),
            "author" => e.author = val.to_string(),
            "licence" => e.licence = val.to_string(),
            _ => {}
        }
    }
    out
}

fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() {
            walk(base, &p, out);
        } else {
            let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            out.push(rel);
        }
    }
}

fn all_files(dir: &Path) -> Vec<String> {
    let mut v = Vec::new();
    walk(dir, dir, &mut v);
    v.sort();
    v
}

/// Files (relative, '/'-separated) matched by a path or a last-segment `*` glob.
fn matches(files: &[String], pat: &str) -> Vec<String> {
    let (dir, last) = match pat.rsplit_once('/') {
        Some((d, l)) => (format!("{d}/"), l),
        None => (String::new(), pat),
    };
    files
        .iter()
        .filter(|f| {
            let Some(name) = f.strip_prefix(dir.as_str()) else { return false };
            if name.contains('/') {
                return false;
            }
            match last.split_once('*') {
                None => name == last,
                Some((pre, post)) => {
                    name.len() >= pre.len() + post.len()
                        && name.starts_with(pre)
                        && name.ends_with(post)
                }
            }
        })
        .cloned()
        .collect()
}

fn has_word(hay: &str, word: &str) -> bool {
    let b = hay.as_bytes();
    hay.match_indices(word).any(|(i, _)| {
        let before = i == 0 || !b[i - 1].is_ascii_alphanumeric();
        let j = i + word.len();
        let after = j >= b.len() || !b[j].is_ascii_alphanumeric();
        before && after
    })
}

fn has_marker(text: &str) -> bool {
    let t = text.to_lowercase();
    ["licensed", "license", "licence", "creative commons", "cc by"]
        .iter()
        .any(|m| t.contains(m))
        || has_word(&t, "copyright")
}

fn check(dir: &Path) -> Result<(), Vec<String>> {
    let note = dir.join("THIRD-PARTY.md");
    let text = match fs::read_to_string(&note) {
        Ok(t) => t,
        Err(e) => return Err(vec![format!("cannot read {}: {e}", note.display())]),
    };
    let entries = parse(&text);
    let files = all_files(dir);
    let mut errs = Vec::new();
    let mut covered: Vec<String> = Vec::new();
    for e in &entries {
        for (k, v) in [("Source", &e.source), ("Author", &e.author), ("Licence", &e.licence)] {
            if v.is_empty() {
                errs.push(format!("entry '{}' has no {k}", e.name));
            }
        }
        if e.files.is_empty() {
            errs.push(format!("entry '{}' lists no Files", e.name));
        }
        for p in &e.files {
            let m = matches(&files, p);
            if m.is_empty() {
                errs.push(format!("entry '{}' names '{p}', which matches no file", e.name));
            }
            covered.extend(m);
        }
    }
    for f in &files {
        if f == "THIRD-PARTY.md" || covered.contains(f) {
            continue;
        }
        let bytes = fs::read(dir.join(f)).unwrap_or_default();
        if has_marker(&String::from_utf8_lossy(&bytes)) {
            errs.push(format!("unlisted file '{f}' carries a third-party marker"));
        }
    }
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

fn repo_fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

fn repo_entries() -> (Vec<String>, Vec<Entry>) {
    let dir = repo_fixtures();
    let text = fs::read_to_string(dir.join("THIRD-PARTY.md"))
        .unwrap_or_else(|e| panic!("fixtures/THIRD-PARTY.md is missing or unreadable: {e}"));
    (all_files(&dir), parse(&text))
}

fn covering<'a>(files: &[String], entries: &'a [Entry], f: &str) -> Vec<&'a Entry> {
    assert!(files.iter().any(|x| x == f), "fixtures/{f} does not exist");
    entries
        .iter()
        .filter(|e| e.files.iter().any(|p| matches(files, p).iter().any(|m| m == f)))
        .collect()
}

struct Tmp(PathBuf);
impl Tmp {
    fn new(suffix: &str) -> Tmp {
        let p = std::env::temp_dir().join(format!("G08-{}-{suffix}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }
    fn put(&self, rel: &str, body: &str) {
        let p = self.0.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const VALID_NOTE: &str = "# Third party\n\n## thing\n- **Files:** `a.html`, `ev/a.*`\n\
- **Source:** https://example.org/\n- **Author:** Someone\n- **Licence:** CC BY-SA 4.0\n";

fn valid_dir(suffix: &str) -> Tmp {
    let t = Tmp::new(suffix);
    t.put("THIRD-PARTY.md", VALID_NOTE);
    t.put("a.html", "<p>copied</p>");
    t.put("ev/a.css", "p{}");
    t
}

#[test]
fn g08_ac1_named_files_are_covered() {
    let (files, entries) = repo_entries();
    let named = [
        "httpforever.html",
        "css1-float-5526c.html",
        "evidence/css1-float-5526c.reference.gif",
        "acid2.html",
    ];
    for f in named {
        assert!(
            !covering(&files, &entries, f).is_empty(),
            "G08-AC-1: no entry in THIRD-PARTY.md covers fixtures/{f}"
        );
    }
    let hf: Vec<&String> = files.iter().filter(|f| f.starts_with("evidence/httpforever.")).collect();
    assert!(!hf.is_empty(), "no fixtures/evidence/httpforever.* files found");
    for f in hf {
        assert!(
            !covering(&files, &entries, f).is_empty(),
            "G08-AC-1: no entry in THIRD-PARTY.md covers fixtures/{f}"
        );
    }
}

#[test]
fn g08_ac2_entries_have_source_author_licence() {
    let (_files, entries) = repo_entries();
    assert!(!entries.is_empty(), "G08-AC-2: THIRD-PARTY.md has no entries");
    for e in &entries {
        assert!(!e.source.is_empty(), "G08-AC-2: entry '{}' has no Source", e.name);
        assert!(!e.author.is_empty(), "G08-AC-2: entry '{}' has no Author", e.name);
        assert!(!e.licence.is_empty(), "G08-AC-2: entry '{}' has no Licence", e.name);
    }
}

#[test]
fn g08_ac2_httpforever_links_cc_by_sa_text() {
    let (files, entries) = repo_entries();
    let cov = covering(&files, &entries, "httpforever.html");
    assert!(!cov.is_empty(), "G08-AC-2: no entry covers httpforever.html");
    assert!(
        cov.iter().any(|e| e.licence.contains("https://creativecommons.org/licenses/by-sa/4.0/")),
        "G08-AC-2: the httpforever entry's Licence does not link https://creativecommons.org/licenses/by-sa/4.0/"
    );
}

#[test]
fn g08_ac3_repository_fixtures_pass_check() {
    if let Err(errs) = check(&repo_fixtures()) {
        panic!("G08-AC-3: check failed on fixtures/:\n{}", errs.join("\n"));
    }
}

#[test]
fn g08_ac3_valid_temp_dir_passes() {
    let t = valid_dir("valid");
    assert_eq!(check(&t.0), Ok(()));
}

#[test]
fn g08_ac3_unlisted_licensed_file_fails() {
    let t = valid_dir("unlisted");
    t.put("sub/copied.html", "<p>Licensed CC BY-SA 4.0</p>");
    let errs = check(&t.0).expect_err("G08-AC-3: an unlisted marker file must fail");
    assert!(errs.iter().any(|e| e.contains("sub/copied.html")), "not named: {errs:?}");
}

#[test]
fn g08_ac3_entry_naming_missing_file_fails() {
    let t = valid_dir("missing");
    t.put(
        "THIRD-PARTY.md",
        &format!("{VALID_NOTE}\n## gone\n- **Files:** `nope.html`\n- **Source:** s\n- **Author:** a\n- **Licence:** l\n"),
    );
    let errs = check(&t.0).expect_err("G08-AC-3: an entry naming a missing file must fail");
    assert!(errs.iter().any(|e| e.contains("nope.html")), "not named: {errs:?}");
}

#[test]
fn g08_ac3_entry_missing_field_fails() {
    let t = valid_dir("nofield");
    t.put(
        "THIRD-PARTY.md",
        "## x\n- **Files:** `a.html`\n- **Source:** s\n- **Author:** \n- **Licence:** l\n",
    );
    let errs = check(&t.0).expect_err("an entry without an author must fail");
    assert!(errs.iter().any(|e| e.contains("Author")), "not named: {errs:?}");
}

#[test]
fn g08_ac3_non_markers_pass() {
    let t = valid_dir("nonmarker");
    t.put("entities.html", "<p>&copy; 2026</p>");
    t.put("own.html", "<p>&copy; Stele. All rights reserved.</p>");
    assert_eq!(check(&t.0), Ok(()));
}

#[test]
fn g08_ac3_markers_detected() {
    for m in ["licensed", "License", "LICENCE", "Copyright 2020", "Creative Commons", "cc by 4.0"] {
        assert!(has_marker(m), "{m} should be a marker");
    }
    assert!(!has_marker("&copy; all rights reserved"));
}
