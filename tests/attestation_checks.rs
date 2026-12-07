//! B07's own tests. This first part pins B02-AC-8, B02-AC-10 and B02-AC-11:
//! `accept.sh` flags and the A6 lines the attestation checks will sit beside.
//!
//! `accept.sh` runs from a scratch copy under `<tmp>/B07/`, never from the
//! repository root. `PATH` is one scratch directory of symlinks to the system
//! tools the script needs, with no `cargo` (so no build happens), or a stub
//! `cargo` that fails, where a failing host block is wanted.

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

const TOOLS: &[&str] = &[
    "bash", "sh", "grep", "sed", "diff", "cat", "wc", "head", "tail", "cmp", "file", "rm", "cp",
    "mktemp", "sort", "tr", "printf", "env",
];

fn sys_tool(name: &str) -> Option<PathBuf> {
    for dir in ["/usr/bin", "/bin"] {
        let p = Path::new(dir).join(name);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

fn write_exec(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

struct Scratch {
    root: PathBuf,
    bin: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Scratch {
        let root = std::env::temp_dir()
            .join("B07")
            .join(format!("{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(root.join("src/dom")).unwrap();
        fs::create_dir_all(root.join("ci")).unwrap();
        for t in TOOLS {
            if let Some(p) = sys_tool(t) {
                symlink(p, bin.join(t)).unwrap();
            }
        }
        let accept = Path::new(env!("CARGO_MANIFEST_DIR")).join("accept.sh");
        fs::copy(accept, root.join("accept.sh")).unwrap();
        Scratch { root, bin }
    }

    fn ast(&self, body: &str) {
        fs::write(self.root.join("src/dom/ast.rs"), body).unwrap();
    }

    fn audit_stub(&self, exit: i32) {
        write_exec(
            &self.root.join("ci/ensure-audit-tools.sh"),
            &format!("#!/bin/sh\necho stub-ensure-audit-tools\nexit {exit}\n"),
        );
    }

    /// Run the scratch accept.sh; returns (colour-stripped stdout lines, exit code).
    fn run(&self, args: &[&str]) -> (Vec<String>, i32) {
        let out = Command::new(self.bin.join("bash"))
            .arg("accept.sh")
            .args(args)
            .current_dir(&self.root)
            .env_clear()
            .env("PATH", &self.bin)
            .env("HOME", &self.root)
            .output()
            .unwrap();
        let text = strip_colour(&String::from_utf8_lossy(&out.stdout));
        let lines = text.lines().map(|l| l.to_string()).collect();
        (lines, out.status.code().expect("accept.sh killed by a signal"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn strip_colour(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' && it.peek() == Some(&'[') {
            it.next();
            while let Some(&d) = it.peek() {
                it.next();
                if d == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn fails(lines: &[String]) -> Vec<&String> {
    lines.iter().filter(|l| l.starts_with("FAIL ")).collect()
}

fn find<'a>(lines: &'a [String], prefix: &str) -> Vec<&'a String> {
    lines.iter().filter(|l| l.contains(prefix)).collect()
}

// ---------------------------------------------------------------------------
// B02-AC-8: `--tty-only` runs only the host block and ends ACCEPT/REJECT (--tty-only).

#[test]
fn b02_ac8_tty_only_accepts_and_runs_only_the_host_block() {
    let s = Scratch::new("ac8-accept");
    s.ast("pub enum Node { Text }\n");
    s.audit_stub(0);
    let (lines, code) = s.run(&["--tty-only"]);
    for label in ["A1", "A2", "A4", "A5z", "A6", "A7"] {
        assert!(
            !lines.iter().any(|l| l.contains(&format!("{label}:")) || l.contains(&format!("{label} "))),
            "B02-AC-8: --tty-only printed a {label} line: {lines:#?}"
        );
    }
    assert!(!find(&lines, "A3").is_empty(), "B02-AC-8: no A3 host-block line: {lines:#?}");
    assert!(fails(&lines).is_empty(), "B02-AC-8: unexpected FAIL: {lines:#?}");
    let last = lines.last().expect("no output");
    assert!(last.starts_with("ACCEPT (--tty-only)"), "B02-AC-8: last line {last:?}");
    assert_eq!(code, 0, "B02-AC-8: ACCEPT (--tty-only) must exit 0");
}

#[test]
fn b02_ac8_tty_only_rejects_when_the_host_block_fails() {
    let s = Scratch::new("ac8-reject");
    s.ast("pub enum Node { Text }\n");
    s.audit_stub(0);
    // a cargo that always fails: the host build fails, so the host block fails
    write_exec(&s.bin.join("cargo"), "#!/bin/sh\nexit 1\n");
    let (lines, code) = s.run(&["--tty-only"]);
    assert!(
        lines.iter().any(|l| l.starts_with("FAIL A3")),
        "B02-AC-8: expected a FAIL A3 line: {lines:#?}"
    );
    for label in ["A1:", "A4:", "A6 ", "A7:"] {
        assert!(
            !lines.iter().any(|l| l.contains(label)),
            "B02-AC-8: --tty-only printed a {label} line: {lines:#?}"
        );
    }
    let last = lines.last().expect("no output");
    assert!(last.starts_with("REJECT (--tty-only)"), "B02-AC-8: last line {last:?}");
    assert_eq!(code, 1, "B02-AC-8: REJECT (--tty-only) must exit 1");
}

// ---------------------------------------------------------------------------
// B02-AC-10: the A6 covenant fails when src/dom/ast.rs contains `script` in any case.

fn covenant(name: &str, ast: &str) -> (Vec<String>, i32) {
    let s = Scratch::new(name);
    s.ast(ast);
    s.audit_stub(3);
    s.run(&[])
}

#[test]
fn b02_ac10_covenant_fails_on_lowercase_script() {
    let (lines, code) = covenant("ac10-lower", "pub enum Node { script }\n");
    assert!(
        lines.iter().any(|l| l.starts_with("FAIL A6 covenant")),
        "B02-AC-10: no FAIL A6 covenant line: {lines:#?}"
    );
    assert!(!lines.iter().any(|l| l.starts_with("PASS A6 covenant")), "{lines:#?}");
    assert_eq!(code, 1, "B02-AC-10: the run must exit 1");
}

#[test]
fn b02_ac10_covenant_fails_on_uppercase_and_mixed_case_script() {
    for (n, body) in [("ac10-upper", "pub enum Node { SCRIPT }\n"), ("ac10-mixed", "// a ScRiPt tag\n")] {
        let (lines, code) = covenant(n, body);
        assert!(
            lines.iter().any(|l| l.starts_with("FAIL A6 covenant")),
            "B02-AC-10: no FAIL A6 covenant line for {body:?}: {lines:#?}"
        );
        assert_eq!(code, 1, "B02-AC-10: the run must exit 1 for {body:?}");
    }
}

#[test]
fn b02_ac10_covenant_passes_without_script() {
    let (lines, _code) = covenant("ac10-clean", "pub enum Node { Text, Element }\n");
    assert!(
        lines.iter().any(|l| l.starts_with("PASS A6 covenant")),
        "B02-AC-10: no PASS A6 covenant line: {lines:#?}"
    );
    assert!(!lines.iter().any(|l| l.starts_with("FAIL A6")), "{lines:#?}");
}

// ---------------------------------------------------------------------------
// B02-AC-11: the A6 audit-tooling line and A7 are pending whatever
// ci/ensure-audit-tools.sh returns, so they never fail the run.

#[test]
fn b02_ac11_audit_tooling_and_a7_are_pending_whatever_the_script_returns() {
    // Baseline: with no binary, the checks that fail anyway are A1, A4 and A5z.
    let mut baseline: Option<Vec<String>> = None;
    for exit in [0, 3, 1] {
        let s = Scratch::new(&format!("ac11-exit{exit}"));
        s.ast("pub enum Node { Text }\n");
        s.audit_stub(exit);
        let (lines, _code) = s.run(&[]);

        let tooling = find(&lines, "A6 audit tooling");
        assert_eq!(tooling.len(), 1, "B02-AC-11 (exit {exit}): {lines:#?}");
        assert!(
            tooling[0].starts_with("···· "),
            "B02-AC-11 (exit {exit}): A6 audit tooling must be pending: {:?}",
            tooling[0]
        );
        let a7: Vec<_> = lines.iter().filter(|l| l.contains("A7:")).collect();
        assert_eq!(a7.len(), 1, "B02-AC-11 (exit {exit}): {lines:#?}");
        assert!(a7[0].starts_with("···· "), "B02-AC-11 (exit {exit}): A7 not pending: {:?}", a7[0]);

        let f: Vec<String> = fails(&lines).into_iter().cloned().collect();
        assert!(
            !f.iter().any(|l| l.contains("A6 audit") || l.contains("A7") || l.contains("ensure-audit-tools")),
            "B02-AC-11 (exit {exit}): a FAIL from the audit tooling or A7: {f:#?}"
        );
        // the FAIL lines are the same whatever the script returned
        match &baseline {
            None => baseline = Some(f),
            Some(b) => assert_eq!(&f, b, "B02-AC-11 (exit {exit}): FAIL lines changed with the script's exit"),
        }
    }
}

#[test]
fn b02_ac11_audit_tooling_alone_never_rejects_the_run() {
    // No ast.rs and no failing check reachable without a binary is not
    // constructible, so compare the verdict: exit 1 comes only from the
    // binary checks, and the script's exit status does not move it.
    let mut codes = Vec::new();
    for exit in [0, 3, 1] {
        let s = Scratch::new(&format!("ac11b-exit{exit}"));
        s.ast("pub enum Node { Text }\n");
        s.audit_stub(exit);
        let (lines, code) = s.run(&[]);
        assert!(
            !lines.iter().any(|l| l.starts_with("FAIL") && l.contains("audit")),
            "B02-AC-11 (exit {exit}): {lines:#?}"
        );
        codes.push(code);
    }
    assert!(codes.windows(2).all(|w| w[0] == w[1]), "B02-AC-11: exit codes differ: {codes:?}");
}
