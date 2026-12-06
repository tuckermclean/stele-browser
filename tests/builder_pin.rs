//! Pins for node B06 (builder). The `b03_*` cases pin imported B03 criteria about
//! `.github/workflows/m0-acceptance.yml` that B06 keeps (B03-AC-1, the image pin, is
//! superseded by B06 and is not pinned here). B06's own tests will be appended later.
//!
//! The workflow is read as text: comments are dropped, jobs are split by indentation
//! (two spaces under `jobs:`) and steps by `      - ` lines, so each check is scoped to
//! its job and step.

use std::fs;

fn workflow() -> Vec<String> {
    let p = concat!(env!("CARGO_MANIFEST_DIR"), "/.github/workflows/m0-acceptance.yml");
    fs::read_to_string(p)
        .expect("read m0-acceptance.yml")
        .lines()
        .filter(|l| !l.trim_start().starts_with('#') && !l.trim().is_empty())
        .map(|l| l.to_string())
        .collect()
}

fn indent(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

/// Lines of the top-level block `key:` (excluding the key line).
fn top_block(lines: &[String], key: &str) -> Vec<String> {
    let start = lines
        .iter()
        .position(|l| l.trim_end() == format!("{key}:") || l.trim_end() == format!("\"{key}\":"))
        .unwrap_or_else(|| panic!("no top-level `{key}:`"));
    lines[start + 1..]
        .iter()
        .take_while(|l| indent(l) > 0)
        .cloned()
        .collect()
}

/// Lines of job `name` (excluding the `  name:` line).
fn job(name: &str) -> Vec<String> {
    let lines = workflow();
    let jobs = top_block(&lines, "jobs");
    let start = jobs
        .iter()
        .position(|l| indent(l) == 2 && l.trim() == format!("{name}:"))
        .unwrap_or_else(|| panic!("no job `{name}`"));
    jobs[start + 1..].iter().take_while(|l| indent(l) > 2).cloned().collect()
}

/// Job-level lines (before `steps:`).
fn job_head(j: &[String]) -> Vec<String> {
    j.iter().take_while(|l| l.trim_end() != "    steps:").cloned().collect()
}

/// Steps of a job; each step's `- ` marker is replaced by spaces so its keys sit at indent 8.
fn steps(j: &[String]) -> Vec<Vec<String>> {
    let s = j.iter().position(|l| l.trim_end() == "    steps:").expect("steps:");
    let mut out: Vec<Vec<String>> = Vec::new();
    for l in &j[s + 1..] {
        if indent(l) == 6 && l.trim_start().starts_with("- ") {
            out.push(vec![format!("        {}", &l[8..])]);
        } else if let Some(cur) = out.last_mut() {
            cur.push(l.clone());
        }
    }
    out
}

fn step_text(s: &[String]) -> String {
    s.join("\n")
}

/// Step-level `key: value` (indent 8).
fn step_key(s: &[String], key: &str) -> Option<String> {
    s.iter()
        .find(|l| indent(l) == 8 && l.trim_start().starts_with(&format!("{key}:")))
        .map(|l| l.trim_start()[key.len() + 1..].trim().to_string())
}

fn find_step<'a>(st: &'a [Vec<String>], pred: impl Fn(&str) -> bool, what: &str) -> (usize, &'a Vec<String>) {
    st.iter()
        .enumerate()
        .find(|(_, s)| pred(&step_text(s)))
        .unwrap_or_else(|| panic!("no step: {what}"))
}

fn assert_always(s: &[String], what: &str) {
    assert_eq!(step_key(s, "if").as_deref(), Some("always()"), "{what} must have `if: always()`");
}

#[test]
fn b03_ac2_triggers_pr_push_packet_main_and_dispatch() {
    let lines = workflow();
    let on = top_block(&lines, "on");
    let has = |k: &str| on.iter().any(|l| indent(l) == 2 && l.trim_start().starts_with(&format!("{k}:")));
    assert!(has("pull_request"), "pull_request trigger");
    assert!(has("workflow_dispatch"), "workflow_dispatch trigger");
    assert!(has("push"), "push trigger");
    let p = on.iter().position(|l| indent(l) == 2 && l.trim_start().starts_with("push:")).unwrap();
    let push: Vec<&String> = on[p + 1..].iter().take_while(|l| indent(l) > 2).collect();
    let br = push.iter().find(|l| l.trim_start().starts_with("branches:")).expect("push branches");
    assert!(br.contains("\"packet/**\"") || br.contains("'packet/**'"), "push branches packet/**: {br}");
    assert!(br.contains("\"main\"") || br.contains("'main'"), "push branches main: {br}");
    // pull_request is unfiltered: no branches/paths under it
    let q = on.iter().position(|l| indent(l) == 2 && l.trim_start().starts_with("pull_request:")).unwrap();
    let pr: Vec<&String> = on[q + 1..].iter().take_while(|l| indent(l) > 2).collect();
    assert!(pr.is_empty(), "pull_request must not be filtered: {pr:?}");
}

#[test]
fn b03_ac3_build_in_container_runs_accept_then_unit_tests_always() {
    let b = job("build");
    let head = job_head(&b).join("\n");
    assert!(head.contains("    container:"), "build job has a container");
    let c = head.split("    container:").nth(1).unwrap();
    let c_block: Vec<&str> = c.lines().skip(1).take_while(|l| indent(l) > 4).collect();
    assert!(
        c_block.iter().any(|l| indent(l) == 6 && l.trim_start().starts_with("image:") && l.trim().len() > "image:".len()),
        "container has an image: {c_block:?}"
    );
    let st = steps(&b);
    let (ia, _) = find_step(&st, |t| t.contains("./accept.sh --tty-only"), "accept.sh --tty-only");
    let (iu, unit) = find_step(&st, |t| t.contains("cargo test --workspace --locked"), "cargo test");
    assert!(ia < iu, "accept.sh --tty-only runs before cargo test");
    assert_always(unit, "the unit-test step");
}

#[test]
fn b03_ac4_build_uploads_host_binary_and_renders_always() {
    let b = job("build");
    let st = steps(&b);
    let (_, host) = find_step(
        &st,
        |t| t.contains("actions/upload-artifact") && t.contains("name: stele-host"),
        "upload stele-host",
    );
    assert!(step_text(host).contains("path: target/release/stele"), "stele-host path");
    assert_always(host, "the stele-host upload");
    let (_, r) = find_step(
        &st,
        |t| t.contains("actions/upload-artifact") && t.contains("name: renders"),
        "upload renders",
    );
    assert_always(r, "the renders upload");
}

#[test]
fn b03_ac5_build_i486_canonical_pipeline_and_upload() {
    let b = job("build");
    let st = steps(&b);
    let (ib, build) = find_step(&st, |t| t.contains("cargo build --release") && t.contains("i486-monolith-linux-musl.json"), "i486 build");
    let t = step_text(build);
    for needle in [
        "libgcc_eh.a",
        "libunwind.a",
        "-Cpanic=immediate-abort",
        "RUSTFLAGS=",
        "--target targets/i486-monolith-linux-musl.json",
        "-Zbuild-std=std,panic_abort",
        "-Zjson-target-spec",
    ] {
        assert!(t.contains(needle), "i486 build step lacks `{needle}`");
    }
    let rf = t.lines().find(|l| l.contains("RUSTFLAGS=")).unwrap();
    assert!(rf.contains("-Cpanic=immediate-abort"), "RUSTFLAGS carries -Cpanic=immediate-abort: {rf}");
    let (iu, up) = find_step(&st, |t| t.contains("actions/upload-artifact") && t.contains("name: stele-i486"), "upload stele-i486");
    assert!(ib < iu, "upload follows build");
    assert!(step_text(up).contains("path: target/i486-monolith-linux-musl/release/stele"));
}

#[test]
fn b03_ac7_x11_smoke_is_non_gating() {
    let j = job("x11-smoke");
    let head = job_head(&j);
    assert!(
        head.iter().any(|l| indent(l) == 4 && l.trim() == "continue-on-error: true"),
        "x11-smoke job has `continue-on-error: true`"
    );
}

// ---------------------------------------------------------------------------------------
// B06's own tests: the builder pin file, its use in the workflows, the audit layer and
// its rebuild workflow. Every subject is read as text from a repository file; a missing
// file makes the test fail with a clear message.
// ---------------------------------------------------------------------------------------

const B06_REF_PREFIX: &str = "ghcr.io/tuckermclean/monolith-builder@sha256:";

fn b06_read(rel: &str) -> String {
    let p = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), rel);
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("B06: cannot read `{rel}` ({p}): {e}"))
}

fn b06_is_hex(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn b06_ref_ok(s: &str) -> bool {
    s.strip_prefix(B06_REF_PREFIX).is_some_and(|d| b06_is_hex(d, 64))
}

/// The pin file's single reference (panics unless there is exactly one non-comment line).
fn b06_pin_ref() -> String {
    let t = b06_read("ci/monolith-builder.image");
    let v: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')).collect();
    assert_eq!(v.len(), 1, "ci/monolith-builder.image must hold exactly one non-comment line: {v:?}");
    v[0].to_string()
}

/// (file name, text) of every file directly under .github/workflows/.
fn b06_workflow_files() -> Vec<(String, String)> {
    let dir = format!("{}/.github/workflows", env!("CARGO_MANIFEST_DIR"));
    let mut out = Vec::new();
    for e in fs::read_dir(&dir).unwrap_or_else(|e| panic!("B06: cannot read {dir}: {e}")) {
        let e = e.expect("dir entry");
        if e.path().is_file() {
            let name = e.file_name().to_string_lossy().to_string();
            let text = fs::read_to_string(e.path()).unwrap_or_else(|e| panic!("B06: read {name}: {e}"));
            out.push((name, text));
        }
    }
    out.sort();
    assert!(!out.is_empty(), "no workflow files");
    out
}

/// Lines of a workflow with comments and blanks dropped.
fn b06_code_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#') && !l.trim().is_empty())
        .map(|l| l.to_string())
        .collect()
}

/// Jobs of a workflow: (name, lines after the `  name:` line).
fn b06_jobs(lines: &[String]) -> Vec<(String, Vec<String>)> {
    let start = lines.iter().position(|l| l.trim_end() == "jobs:").expect("workflow has `jobs:`");
    let body: Vec<String> = lines[start + 1..].iter().take_while(|l| indent(l) > 0).cloned().collect();
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for l in body {
        if indent(&l) == 2 && l.trim_end().ends_with(':') {
            out.push((l.trim().trim_end_matches(':').to_string(), Vec::new()));
        } else if let Some(cur) = out.last_mut() {
            cur.1.push(l);
        }
    }
    out
}

fn b06_unquote(s: &str) -> &str {
    let s = s.trim();
    s.trim_matches(|c| c == '"' || c == '\'')
}

#[test]
fn b06_ac1_pin_file_holds_one_digest_reference() {
    let r = b06_pin_ref();
    assert!(b06_ref_ok(&r), "pin line is not `{B06_REF_PREFIX}<64 lowercase hex>` exactly: `{r}`");
}

#[test]
fn b06_ac2_no_workflow_names_the_builder_image_directly() {
    let pin = b06_pin_ref();
    let digest = pin.strip_prefix(B06_REF_PREFIX).unwrap_or_else(|| panic!("pin not a digest ref: {pin}"));
    for (name, text) in b06_workflow_files() {
        for (i, l) in text.lines().enumerate() {
            let at = format!("{name}:{}: {l}", i + 1);
            let mut scan = l;
            while let Some(p) = scan.find("monolith-builder@") {
                let after = &scan[p + "monolith-builder@".len()..];
                assert!(after.starts_with("sha256:[0-9a-f]{64}"), "digest ref of the builder image: {at}");
                scan = after;
            }
            assert!(!l.contains("monolith-builder:"), "tag of the builder image: {at}");
            assert!(!l.contains(digest), "the pin file's digest: {at}");
            let mut rest = l;
            while let Some(p) = rest.find("sha256:") {
                let after = &rest[p + 7..];
                assert!(after.len() < 64 || !b06_is_hex(&after[..64], 64), "a sha256:<64 hex> digest: {at}");
                rest = after;
            }
        }
    }
}

fn b06_needs(head: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let Some(p) = head.iter().position(|l| indent(l) == 4 && l.trim_start().starts_with("needs:")) else {
        return out;
    };
    let v = head[p].trim_start()["needs:".len()..].trim();
    if !v.is_empty() {
        for x in v.trim_matches(|c| c == '[' || c == ']').split(',') {
            out.push(b06_unquote(x).to_string());
        }
    } else {
        for l in head[p + 1..].iter().take_while(|l| indent(l) > 4) {
            if let Some(x) = l.trim_start().strip_prefix("- ") {
                out.push(b06_unquote(x).to_string());
            }
        }
    }
    out
}

fn b06_check_resolve_use(file: &str) {
    let text = b06_read(&format!(".github/workflows/{file}"));
    let lines = b06_code_lines(&text);
    let jobs = b06_jobs(&lines);
    let ri = jobs
        .iter()
        .find(|(n, _)| n == "resolve-image")
        .unwrap_or_else(|| panic!("{file}: no job `resolve-image`"));
    let body = ri.1.join("\n");
    assert!(body.contains("ci/monolith-builder.image"), "{file}: resolve-image does not read ci/monolith-builder.image");
    assert!(
        body.contains(r"^ghcr\.io/tuckermclean/monolith-builder@sha256:[0-9a-f]{64}$"),
        "{file}: resolve-image lacks the validation regex"
    );
    let mut with_container = 0;
    for (name, j) in &jobs {
        let head: Vec<String> = j.iter().take_while(|l| l.trim_end() != "    steps:").cloned().collect();
        let Some(c) = head.iter().position(|l| indent(l) == 4 && l.trim_start().starts_with("container:")) else {
            continue;
        };
        with_container += 1;
        let inline = head[c].trim_start()["container:".len()..].trim().to_string();
        assert!(inline.is_empty(), "{file}: job {name}: container must be a block with `image:`, got `{inline}`");
        let image = head[c + 1..]
            .iter()
            .take_while(|l| indent(l) > 4)
            .find(|l| indent(l) == 6 && l.trim_start().starts_with("image:"))
            .unwrap_or_else(|| panic!("{file}: job {name}: container has no image:"))
            .trim_start()["image:".len()..]
            .trim()
            .to_string();
        let v = b06_unquote(&image);
        let ok = v
            .strip_prefix("${{")
            .and_then(|r| r.strip_suffix("}}"))
            .map(|r| r.trim())
            .and_then(|r| r.strip_prefix("needs.resolve-image.outputs."))
            .is_some_and(|o| !o.is_empty() && o.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'));
        assert!(ok, "{file}: job {name}: image must be `${{{{ needs.resolve-image.outputs.<name> }}}}`, got `{image}`");
        assert!(b06_needs(&head).iter().any(|n| n == "resolve-image"), "{file}: job {name}: needs lacks resolve-image");
    }
    assert!(with_container > 0, "{file}: no job with a container");
}

#[test]
fn b06_ac2_container_jobs_use_the_resolve_image_output() {
    for f in ["build-substrate.yml", "m0-acceptance.yml"] {
        b06_check_resolve_use(f);
    }
}

/// Logical lines of a Dockerfile: backslash continuations joined, comments dropped.
fn b06_dockerfile_lines(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for raw in text.lines() {
        if cur.is_empty() && (raw.trim_start().starts_with('#') || raw.trim().is_empty()) {
            continue;
        }
        if let Some(s) = raw.trim_end().strip_suffix('\\') {
            cur.push_str(s);
            cur.push(' ');
        } else {
            cur.push_str(raw);
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn b06_script_version(script: &str, var: &str) -> String {
    let key = format!("{var}=\"");
    let l = script
        .lines()
        .find(|l| l.trim_start().starts_with(&key))
        .unwrap_or_else(|| panic!("ci/ensure-audit-tools.sh has no {var}=\"...\""));
    let r = &l.trim_start()[key.len()..];
    r[..r.find('"').expect("closing quote")].to_string()
}

/// Segments (split on &&, ||, ;) of a logical line that contain `cargo install`.
fn b06_install_segments(line: &str) -> Vec<Vec<String>> {
    let flat = line.replace("&&", ";").replace("||", ";");
    flat.split(';')
        .filter(|s| s.contains("cargo install"))
        .map(|s| s.split_whitespace().map(|t| b06_unquote(t).to_string()).collect())
        .collect()
}

#[test]
fn b06_ac4_audit_dockerfile_from_pin_and_exact_installs() {
    let pin = b06_pin_ref();
    let df = b06_read("tools/monolith-builder-audit.Dockerfile");
    let lines = b06_dockerfile_lines(&df);
    let froms: Vec<&String> = lines
        .iter()
        .filter(|l| l.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case("FROM")))
        .collect();
    assert_eq!(froms.len(), 1, "exactly one FROM expected: {froms:?}");
    let image = froms[0]
        .split_whitespace()
        .skip(1)
        .find(|t| !t.starts_with("--"))
        .expect("FROM has an image");
    assert_eq!(image, pin, "FROM image must equal the pin file's reference literally");

    let script = b06_read("ci/ensure-audit-tools.sh");
    let want = [
        ("cargo-auditable", b06_script_version(&script, "CARGO_AUDITABLE_VERSION")),
        ("cargo-audit", b06_script_version(&script, "CARGO_AUDIT_VERSION")),
    ];
    let mut all: Vec<Vec<String>> = Vec::new();
    for l in &lines {
        if l.contains("cargo install") {
            assert!(!l.contains("||"), "no fallback (`||`) on a cargo install line: {l}");
            all.extend(b06_install_segments(l));
        }
    }
    assert_eq!(all.len(), 2, "exactly two `cargo install` (one per tool), got {all:?}");
    for (tool, ver) in &want {
        let segs: Vec<&Vec<String>> = all
            .iter()
            .filter(|s| s.iter().any(|t| t == tool || t.starts_with(&format!("{tool}@"))))
            .collect();
        assert_eq!(segs.len(), 1, "exactly one cargo install of {tool}: {all:?}");
        let s = segs[0];
        let got = s
            .iter()
            .enumerate()
            .find_map(|(i, t)| {
                if t == "--version" {
                    s.get(i + 1).cloned()
                } else if let Some(v) = t.strip_prefix("--version=") {
                    Some(v.to_string())
                } else {
                    t.strip_prefix(&format!("{tool}@")).map(|v| v.to_string())
                }
            })
            .unwrap_or_else(|| panic!("{tool}: no version in {s:?}"));
        assert_eq!(&got, ver, "{tool} version must equal ci/ensure-audit-tools.sh's");
        assert!(s.iter().any(|t| t == "--locked"), "{tool}: --locked missing: {s:?}");
        let root = s.iter().enumerate().any(|(i, t)| {
            (t == "--root" && s.get(i + 1).is_some_and(|v| v == "/usr/local")) || t == "--root=/usr/local"
        });
        assert!(root, "{tool}: --root /usr/local missing: {s:?}");
        for t in s {
            assert!(
                !t.starts_with("--features") && t != "--no-default-features" && t != "-F",
                "{tool}: feature flag `{t}` not allowed"
            );
        }
    }
}

#[test]
fn b06_ac5_rebuild_workflow_dispatch_only_pinned_and_pushes_to_audit_image() {
    let f = ".github/workflows/rebuild-monolith-builder.yml";
    let text = b06_read(f);
    let lines = b06_code_lines(&text);

    // triggers
    let p = lines
        .iter()
        .position(|l| indent(l) == 0 && (l.starts_with("on:") || l.starts_with("\"on\":") || l.starts_with("'on':")))
        .unwrap_or_else(|| panic!("{f}: no top-level `on:`"));
    let inline = lines[p].split_once(':').unwrap().1.trim().to_string();
    let mut trig: Vec<String> = Vec::new();
    if !inline.is_empty() {
        for x in inline.trim_matches(|c| c == '[' || c == ']').split(',') {
            trig.push(b06_unquote(x).to_string());
        }
    } else {
        for l in lines[p + 1..].iter().take_while(|l| indent(l) > 0) {
            let t = l.trim_start();
            if let Some(x) = t.strip_prefix("- ") {
                trig.push(b06_unquote(x).to_string());
            } else if indent(l) == indent(&lines[p + 1]) {
                trig.push(b06_unquote(t.split(':').next().unwrap()).to_string());
            }
        }
    }
    assert_eq!(trig, vec!["workflow_dispatch".to_string()], "{f}: triggers must be workflow_dispatch only");

    // runs-on
    let runs: Vec<&String> = lines.iter().filter(|l| l.trim_start().trim_start_matches("- ").starts_with("runs-on:")).collect();
    assert!(!runs.is_empty(), "{f}: no runs-on");
    for r in runs {
        assert_eq!(r.trim(), "runs-on: ubuntu-26.04", "{f}: runs-on line");
    }

    // uses
    for l in &lines {
        let t = l.trim_start().trim_start_matches("- ");
        let Some(v) = t.strip_prefix("uses:") else { continue };
        let v = b06_unquote(v.split('#').next().unwrap());
        if v.starts_with("./") {
            continue;
        }
        let owner = v.split('/').next().unwrap();
        if owner == "actions" || owner == "github" {
            continue;
        }
        let ok = v.rsplit_once('@').is_some_and(|(_, r)| b06_is_hex(r, 40));
        assert!(ok, "{f}: third-party action not pinned by 40-hex SHA: `{v}`");
    }

    assert!(text.contains("ghcr.io/tuckermclean/stele-builder-audit"), "{f}: push target stele-builder-audit missing");
}

// ---------------------------------------------------------------------------------------
// Added cases (fresh review at 5843902): the AC-5 push target, the AC-4 no-fallback check
// and the AC-2 bare-name check, each read from non-comment logical lines.
// ---------------------------------------------------------------------------------------

/// Drop a trailing ` #` / tab-`#` comment.
fn b06x_strip_trailing_comment(l: &str) -> &str {
    let b = l.as_bytes();
    for i in 1..b.len() {
        if b[i] == b'#' && (b[i - 1] == b' ' || b[i - 1] == b'\t') {
            return &l[..i];
        }
    }
    l
}

/// Non-comment logical lines of a shell-ish text: full-line and trailing comments dropped,
/// `\` continuations joined.
fn b06x_logical_lines(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for raw in text.lines() {
        if raw.trim_start().starts_with('#') {
            continue;
        }
        let l = b06x_strip_trailing_comment(raw).trim_end();
        if let Some(s) = l.strip_suffix('\\') {
            cur.push_str(s);
            cur.push(' ');
        } else {
            cur.push_str(l);
            if !cur.trim().is_empty() {
                out.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// Command segments of a logical line (split on `&&`, `||`, `;`, `|`), as unquoted tokens.
fn b06x_segments(line: &str) -> Vec<Vec<String>> {
    line.replace("&&", ";")
        .replace("||", ";")
        .replace('|', ";")
        .split(';')
        .map(|s| s.split_whitespace().map(|t| b06_unquote(t).to_string()).collect::<Vec<String>>())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Tags given by `--tag X`, `--tag=X`, `-t X`, `-t=X`, `-tX`.
fn b06x_tags(toks: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i].as_str();
        if t == "--tag" || t == "-t" {
            if let Some(v) = toks.get(i + 1) {
                out.push(b06_unquote(v).to_string());
            }
            i += 1;
        } else if let Some(v) = t.strip_prefix("--tag=") {
            out.push(b06_unquote(v).to_string());
        } else if let Some(v) = t.strip_prefix("-t") {
            if !t.starts_with("--") {
                out.push(b06_unquote(v.strip_prefix('=').unwrap_or(v)).to_string());
            }
        }
        i += 1;
    }
    out
}

fn b06x_audit_target(t: &str) -> bool {
    t.starts_with("ghcr.io/tuckermclean/stele-builder-audit:") || t.starts_with("ghcr.io/tuckermclean/stele-builder-audit@")
}

fn b06x_find(toks: &[String], seq: &[&str]) -> Option<usize> {
    (0..toks.len().saturating_sub(seq.len() - 1)).find(|&i| seq.iter().enumerate().all(|(k, s)| toks[i + k] == *s))
}

#[test]
fn b06_ac5_push_flag_and_every_tag_targets_the_audit_image() {
    let f = ".github/workflows/rebuild-monolith-builder.yml";
    let text = b06_read(f);
    let mut builds = 0;
    for line in b06x_logical_lines(&text) {
        for seg in b06x_segments(&line) {
            if let Some(p) = b06x_find(&seg, &["docker", "buildx", "build"]) {
                builds += 1;
                let args = &seg[p..];
                assert!(
                    !args.iter().any(|t| t == "--push=false"),
                    "{f}: `--push=false` in the buildx build: {line}"
                );
                assert!(
                    args.iter().any(|t| t == "--push" || t == "--push=true"),
                    "{f}: the buildx build has no `--push`: {line}"
                );
                let tags = b06x_tags(args);
                assert!(!tags.is_empty(), "{f}: the buildx build has no tag: {line}");
                for t in tags {
                    assert!(b06x_audit_target(&t), "{f}: buildx tag `{t}` is not the audit image: {line}");
                }
            }
            if let Some(p) = b06x_find(&seg, &["docker", "buildx", "imagetools", "create"]) {
                for t in b06x_tags(&seg[p..]) {
                    assert!(b06x_audit_target(&t), "{f}: imagetools tag `{t}` is not the audit image: {line}");
                }
            }
            let push = b06x_find(&seg, &["docker", "push"]).map(|p| p + 2).or_else(|| b06x_find(&seg, &["docker", "image", "push"]).map(|p| p + 3));
            if let Some(p) = push {
                for t in seg[p..].iter().filter(|t| !t.starts_with('-')) {
                    assert!(b06x_audit_target(t), "{f}: docker push target `{t}` is not the audit image: {line}");
                }
            }
        }
    }
    assert!(builds >= 1, "{f}: no `docker buildx build` command");
}

fn b06x_has_word(line: &str, w: &str) -> bool {
    line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|t| t == w)
}

#[test]
fn b06_ac4_dockerfile_has_no_fallback_install() {
    let df = b06_read("tools/monolith-builder-audit.Dockerfile");
    for l in b06_dockerfile_lines(&df) {
        assert!(!l.contains("||"), "no `||` fallback in the Dockerfile: {l}");
        for w in ["binstall", "curl", "wget"] {
            assert!(!b06x_has_word(&l, w), "no `{w}` in the Dockerfile: {l}");
        }
    }
}

#[test]
fn b06_ac2_no_workflow_names_the_builder_image_without_a_digest_regex() {
    let bare = "ghcr.io/tuckermclean/monolith-builder";
    for (name, text) in b06_workflow_files() {
        for l in b06x_logical_lines(&text) {
            let mut scan = l.as_str();
            while let Some(p) = scan.find(bare) {
                let after = &scan[p + bare.len()..];
                assert!(
                    after.starts_with("@sha256:[0-9a-f]{64}"),
                    "{name}: bare builder image name (implicit :latest): {l}"
                );
                scan = after;
            }
        }
    }
}
