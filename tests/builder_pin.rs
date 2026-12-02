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
