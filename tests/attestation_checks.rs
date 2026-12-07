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

// ===========================================================================
// B07-AC-1 .. B07-AC-5: the three standalone attestation checks.
//
// Each check is a Python 3 script under `ci/`, run here as
// `python3 -I ci/<script> <args>` from a scratch directory, with a PATH of
// scratch symlinks (and stubs). accept.sh runs the same scripts on the real
// paths. THE INTERFACE (the tests define it; build to it):
//
// Output, all three scripts (B07-AC-5): exactly ONE line on stdout (stderr is
// scanned too) that, once `\x1b[[0-9;]*m` is stripped, starts with `PASS `,
// `FAIL ` or `PENDING `, followed by the script's own label and a colon:
//   `PASS A6 vendor: ...`   `FAIL A6 provenance: ...`   `PENDING A6 audit: ...`
// A FAIL line names the part that failed (package name, section). Any detail
// lines must not begin with PASS, FAIL or PENDING. Exit code: 0 PASS, 1 FAIL,
// 3 PENDING.
//
// 1. ci/check-vendor.py --lock <Cargo.lock> --vendor <dir> --checksums <file>
//    Label `A6 vendor`. <dir> is `cargo vendor --versioned-dirs` output
//    (`<name>-<version>/.cargo-checksum.json`). A <dir> that does not exist
//    is PENDING (artifact absent). Otherwise, for each [[package]] of the lock:
//      - no `source` and name != stele: FAIL naming it (path dependency);
//      - `registry+` source with a `checksum`: the vendored dir must exist and
//        its `.cargo-checksum.json` `package` must equal the lock checksum;
//      - a `git+` source: passes only as `git+URL?rev=<40 hex>#<the same 40
//        hex>` (`?branch=`, `?tag=`, a short rev, a rev/fragment mismatch
//        FAIL naming the package), and then needs a checksums-file entry
//        whose checksum equals the vendored copy's;
//      - any other package without a lock checksum fails.
//    The checksums file: `#` comment lines and lines of four whitespace
//    separated fields `<name> <version> <source> <checksum>`. Entries not in
//    the lock (the -Zbuild-std std crates) are vendored extras that are
//    accounted for; their vendored copy must match too. The checksum of a
//    vendored copy is SHA-256 (lowercase hex) of the text made of one line
//    `<sha256 of file>  <path>\n` for each entry of the `files` map of its
//    `.cargo-checksum.json`, sorted by path. A vendored dir for a package in
//    neither the lock nor the checksums file (extra), a locked package
//    without a vendored dir (missing) and any mismatch FAIL naming the crate.
//
// 2. ci/check-provenance.py --bin <elf> --metadata <cargo-metadata.json>
//    Label `A6 provenance`. <cargo-metadata.json> is `cargo metadata
//    --format-version=1 -Zjson-target-spec --filter-platform <i486 json>`
//    output; the expected package set is tools/gen-attestations.py's
//    walk_runtime_graph over it (normal edges from the root, proc-macros are
//    leaves and dropped, root dropped), as (name, version) pairs. The ELF's
//    `.dep-v0` section is zlib-compressed cargo-auditable JSON; its set is
//    the packages without `"root": true` and without `"kind": "build"`.
//    No section (or a section that is not zlib JSON) FAILs naming `.dep-v0`;
//    a differing set FAILs naming a package that differs. The binary is only
//    read: its bytes and mtime are unchanged after every run.
//
// 3. ci/check-audit.py --lock <Cargo.lock> --db-url <git url or path>
//    --cache <dir>
//    Label `A6 audit`. Fetches the db with git into `<cache>/advisory-db`
//    (clone, or update); failure to fetch is PENDING. Runs
//    `cargo audit --file <lock> --db <that dir> --no-fetch` (spaced form),
//    found through PATH. `cargo` absent, or exit 101 with "no such command",
//    is PENDING. Exit 0 is PASS and the PASS line contains the db's full
//    `git rev-parse HEAD`; exit 1 is FAIL, naming the crate(s) cargo-audit
//    reported (`Crate: <name>` lines); a warning-only advisory (cargo-audit
//    exit 0) is not a FAIL.
//
// accept.sh runs the three in a full run, under the same labels, and prints
// its own status line (PASS / FAIL / `····` pending) per label.
// ===========================================================================

use std::ffi::OsStr;
use std::process::Stdio;
use std::time::{Duration, SystemTime};

const SHA40: &str = "b95c26d6453ee53b01caf8d1acebc2d65a07a7c8";
const REG: &str = "registry+https://github.com/rust-lang/crates.io-index";

struct Out {
    lines: Vec<String>,
    code: i32,
}

impl Out {
    fn status(&self) -> Vec<&String> {
        self.lines
            .iter()
            .filter(|l| l.starts_with("PASS ") || l.starts_with("FAIL ") || l.starts_with("PENDING "))
            .collect()
    }

    /// Exactly one status line, of `kind`, under `A6 <label>:`; returns it.
    fn expect(&self, kind: &str, label: &str, code: i32, ctx: &str) -> String {
        let st = self.status();
        assert_eq!(st.len(), 1, "{ctx}: want exactly one status line, got {:?} (all: {:#?})", st, self.lines);
        let want = format!("{kind} A6 {label}:");
        assert!(st[0].starts_with(&want), "{ctx}: want a line starting {want:?}, got {:?} (all: {:#?})", st[0], self.lines);
        assert_eq!(self.code, code, "{ctx}: exit code (all: {:#?})", self.lines);
        st[0].clone()
    }
}

struct Work {
    root: PathBuf,
    bin: PathBuf,
}

impl Work {
    fn new(name: &str, tools: &[&str]) -> Work {
        let root = std::env::temp_dir()
            .join("B07")
            .join(format!("{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        for t in tools {
            if let Some(p) = sys_tool(t) {
                let _ = symlink(p, bin.join(t));
            }
        }
        Work { root, bin }
    }

    fn script(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("ci").join(name)
    }

    /// Run `python3 -I ci/<script> args` with PATH = the scratch bin dir.
    fn run(&self, script: &str, args: &[&OsStr]) -> Out {
        let out = Command::new(sys_tool("python3").expect("python3"))
            .arg("-I")
            .arg(Work::script(script))
            .args(args)
            .current_dir(&self.root)
            .env_clear()
            .env("PATH", &self.bin)
            .env("HOME", &self.root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let mut text = strip_colour(&String::from_utf8_lossy(&out.stdout));
        text.push('\n');
        text.push_str(&strip_colour(&String::from_utf8_lossy(&out.stderr)));
        Out {
            lines: text.lines().map(|l| l.to_string()).collect(),
            code: out.status.code().unwrap_or(-1),
        }
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn os(s: &str) -> &OsStr {
    OsStr::new(s)
}

fn run_tool(tool: &str, args: &[&OsStr], cwd: &Path, stdin: Option<&str>) -> String {
    use std::io::Write;
    let mut c = Command::new(sys_tool(tool).unwrap_or_else(|| panic!("no {tool}")))
        .args(args)
        .current_dir(cwd)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(s) = stdin {
        c.stdin.take().unwrap().write_all(s.as_bytes()).unwrap();
    } else {
        drop(c.stdin.take());
    }
    let o = c.wait_with_output().unwrap();
    assert!(o.status.success(), "{tool} {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn sha256(text: &str) -> String {
    let o = run_tool("sha256sum", &[], Path::new("/"), Some(text));
    o.split_whitespace().next().unwrap().to_string()
}

// ---------------------------------------------------------------------------
// vendor check fixtures

/// Write a vendored crate `<vendor>/<dirname>` with the given files; returns
/// the copy checksum (see the interface above). `package` is the registry
/// checksum or None (`null`, as cargo vendor writes for git/path sources).
fn vendor_crate(vendor: &Path, dirname: &str, files: &[(&str, &str)], package: Option<&str>) -> String {
    let dir = vendor.join(dirname);
    fs::create_dir_all(&dir).unwrap();
    let mut sorted: Vec<_> = files.to_vec();
    sorted.sort();
    let mut json = String::new();
    let mut canon = String::new();
    for (i, (p, c)) in sorted.iter().enumerate() {
        fs::write(dir.join(p), c).unwrap();
        let h = sha256(c);
        if i > 0 {
            json.push(',');
        }
        json.push_str(&format!("\"{p}\":\"{h}\""));
        canon.push_str(&format!("{h}  {p}\n"));
    }
    let pkg = package.map_or("null".to_string(), |p| format!("\"{p}\""));
    fs::write(
        dir.join(".cargo-checksum.json"),
        format!("{{\"files\":{{{json}}},\"package\":{pkg}}}"),
    )
    .unwrap();
    sha256(&canon)
}

const REG_SUM: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

struct VendorFx {
    w: Work,
    lock: PathBuf,
    vendor: PathBuf,
    sums: PathBuf,
    git_sum: String,
    std_sum: String,
}

fn git_source(suffix: &str, frag: &str) -> String {
    format!("git+https://github.com/tuckermclean/protolith{suffix}#{frag}")
}

fn lock_text(git_src: &str, extra: &str) -> String {
    format!(
        "# This file is automatically @generated by Cargo.\nversion = 4\n\n\
[[package]]\nname = \"protolith\"\nversion = \"0.1.0\"\nsource = \"{git_src}\"\n\n\
[[package]]\nname = \"regcrate\"\nversion = \"1.0.0\"\nsource = \"{REG}\"\nchecksum = \"{REG_SUM}\"\n\n\
[[package]]\nname = \"stele\"\nversion = \"0.1.0\"\ndependencies = [\n \"protolith\",\n \"regcrate\",\n]\n{extra}"
    )
}

impl VendorFx {
    fn new(name: &str) -> VendorFx {
        let w = Work::new(name, &["sh", "cat", "sha256sum", "git"]);
        let vendor = w.root.join("vendor");
        fs::create_dir_all(&vendor).unwrap();
        let lock = w.root.join("Cargo.lock");
        fs::write(&lock, lock_text(&git_source(&format!("?rev={SHA40}"), SHA40), "")).unwrap();
        vendor_crate(&vendor, "regcrate-1.0.0", &[("src_lib.rs", "pub fn r() {}\n")], Some(REG_SUM));
        let git_sum = vendor_crate(
            &vendor,
            "protolith-0.1.0",
            &[("lib.rs", "pub fn p() {}\n"), ("Cargo.toml", "[package]\n")],
            None,
        );
        let std_sum = vendor_crate(&vendor, "stdcrate-0.2.0", &[("lib.rs", "pub fn s() {}\n")], Some("std-registry-sum"));
        let sums = w.root.join("vendor-checksums.txt");
        let fx = VendorFx { w, lock, vendor, sums, git_sum, std_sum };
        fx.write_sums(&fx.git_sum.clone(), &fx.std_sum.clone());
        fx
    }

    fn write_sums(&self, git: &str, std: &str) {
        fs::write(
            &self.sums,
            format!(
                "# name version source checksum\n\
protolith 0.1.0 {} {git}\n\
stdcrate 0.2.0 {REG} {std}\n",
                git_source(&format!("?rev={SHA40}"), SHA40)
            ),
        )
        .unwrap();
    }

    fn check(&self) -> Out {
        self.w.run(
            "check-vendor.py",
            &[os("--lock"), self.lock.as_os_str(), os("--vendor"), self.vendor.as_os_str(), os("--checksums"), self.sums.as_os_str()],
        )
    }

    fn expect_fail(&self, part: &str, ctx: &str) {
        let out = self.check();
        let line = out.expect("FAIL", "vendor", 1, ctx);
        assert!(line.contains(part), "{ctx}: the FAIL line must name {part:?}: {line:?}");
    }
}

#[test]
fn b07_ac1_vendor_check_passes_on_a_matching_tree() {
    let fx = VendorFx::new("ac1-pass");
    fx.check().expect("PASS", "vendor", 0, "B07-AC-1");
}

#[test]
fn b07_ac1_vendor_check_fails_when_a_crate_checksum_differs() {
    let fx = VendorFx::new("ac1-sum");
    fs::write(
        fx.vendor.join("regcrate-1.0.0/.cargo-checksum.json"),
        "{\"files\":{},\"package\":\"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\"}",
    )
    .unwrap();
    fx.expect_fail("regcrate", "B07-AC-1 registry checksum differs");
}

#[test]
fn b07_ac1_vendor_check_fails_when_a_std_crate_differs_from_the_committed_checksum() {
    let fx = VendorFx::new("ac1-std");
    fx.write_sums(&fx.git_sum.clone(), &"0".repeat(64));
    fx.expect_fail("stdcrate", "B07-AC-1 std crate differs from ci/vendor-checksums.txt");
}

#[test]
fn b07_ac1_vendor_check_fails_when_a_locked_crate_is_missing() {
    let fx = VendorFx::new("ac1-missing");
    fs::remove_dir_all(fx.vendor.join("regcrate-1.0.0")).unwrap();
    fx.expect_fail("regcrate", "B07-AC-1 locked crate missing");
}

#[test]
fn b07_ac1_vendor_check_fails_when_the_vendor_tree_holds_an_extra_crate() {
    let fx = VendorFx::new("ac1-extra");
    vendor_crate(&fx.vendor, "extracrate-9.9.9", &[("lib.rs", "")], Some(REG_SUM));
    fx.expect_fail("extracrate", "B07-AC-1 extra vendored crate");
}

#[test]
fn b07_ac1_vendor_check_fails_on_a_path_dependency_other_than_stele() {
    let fx = VendorFx::new("ac1-path");
    let mut lock = fs::read_to_string(&fx.lock).unwrap();
    lock.push_str("\n[[package]]\nname = \"localdep\"\nversion = \"0.1.0\"\n");
    fs::write(&fx.lock, lock).unwrap();
    fx.expect_fail("localdep", "B07-AC-1 path dependency");
}

#[test]
fn b07_ac1_vendor_check_is_pending_without_a_vendor_tree() {
    let fx = VendorFx::new("ac1-novendor");
    fs::remove_dir_all(&fx.vendor).unwrap();
    fx.check().expect("PENDING", "vendor", 3, "B07-AC-1 no vendor dir");
}

#[test]
fn b07_ac2_git_package_passes_with_a_full_rev_and_a_matching_copy() {
    let fx = VendorFx::new("ac2-pass");
    let line = fx.check().expect("PASS", "vendor", 0, "B07-AC-2");
    assert!(line.starts_with("PASS A6 vendor:"), "{line}");
}

#[test]
fn b07_ac2_git_package_fails_with_a_branch_tag_short_or_mismatched_rev() {
    for (n, src) in [
        ("branch", git_source("?branch=main", SHA40)),
        ("tag", git_source("?tag=v0.1.0", SHA40)),
        ("short", git_source("?rev=b95c26d", SHA40)),
        ("short-both", git_source("?rev=b95c26d", "b95c26d")),
        ("bare", git_source("", SHA40)),
        ("mismatch", git_source(&format!("?rev={SHA40}"), "0000000000000000000000000000000000000000")),
    ] {
        let fx = VendorFx::new(&format!("ac2-{n}"));
        fs::write(&fx.lock, lock_text(&src, "")).unwrap();
        fx.expect_fail("protolith", &format!("B07-AC-2 git source {n}"));
    }
}

#[test]
fn b07_ac2_git_package_fails_when_the_vendored_copy_differs() {
    // the copy changed (file and its files-map entry), the committed checksum did not
    let fx = VendorFx::new("ac2-copy");
    vendor_crate(&fx.vendor, "protolith-0.1.0", &[("lib.rs", "pub fn evil() {}\n"), ("Cargo.toml", "[package]\n")], None);
    fx.expect_fail("protolith", "B07-AC-2 vendored copy differs");
}

#[test]
fn b07_ac2_git_package_fails_when_the_committed_checksum_differs() {
    let fx = VendorFx::new("ac2-sum");
    fx.write_sums(&"f".repeat(64), &fx.std_sum.clone());
    fx.expect_fail("protolith", "B07-AC-2 committed checksum differs");
}

// ---------------------------------------------------------------------------
// provenance check fixtures

const META: &str = r#"{
 "packages": [
  {"id":"stele","name":"stele","version":"0.1.0","source":null,"targets":[{"crate_types":["bin"]}]},
  {"id":"alpha","name":"alpha","version":"1.0.0","source":"registry+https://github.com/rust-lang/crates.io-index","targets":[{"crate_types":["lib"]}]},
  {"id":"beta","name":"beta","version":"2.0.0","source":"git+https://example.invalid/beta?rev=x#x","targets":[{"crate_types":["lib"]}]},
  {"id":"pm","name":"pm","version":"0.1.0","source":"registry+https://github.com/rust-lang/crates.io-index","targets":[{"crate_types":["proc-macro"]}]},
  {"id":"pmdep","name":"pmdep","version":"0.2.0","source":"registry+https://github.com/rust-lang/crates.io-index","targets":[{"crate_types":["lib"]}]},
  {"id":"bdep","name":"bdep","version":"0.3.0","source":"registry+https://github.com/rust-lang/crates.io-index","targets":[{"crate_types":["lib"]}]},
  {"id":"winonly","name":"winonly","version":"0.4.0","source":"registry+https://github.com/rust-lang/crates.io-index","targets":[{"crate_types":["lib"]}]}
 ],
 "resolve": {"root":"stele","nodes":[
  {"id":"stele","deps":[
    {"pkg":"alpha","dep_kinds":[{"kind":null}]},
    {"pkg":"beta","dep_kinds":[{"kind":null}]},
    {"pkg":"pm","dep_kinds":[{"kind":null}]},
    {"pkg":"bdep","dep_kinds":[{"kind":"build"}]}]},
  {"id":"alpha","deps":[]},{"id":"beta","deps":[]},
  {"id":"pm","deps":[{"pkg":"pmdep","dep_kinds":[{"kind":null}]}]},
  {"id":"pmdep","deps":[]},{"id":"bdep","deps":[]},{"id":"winonly","deps":[]}
 ]}
}"#;

fn dep_json(pkgs: &[(&str, &str, &str, &str)]) -> String {
    // (name, version, source, extra json fields)
    let items: Vec<String> = pkgs
        .iter()
        .map(|(n, v, s, x)| format!("{{\"name\":\"{n}\",\"version\":\"{v}\",\"source\":\"{s}\"{x}}}"))
        .collect();
    format!("{{\"packages\":[{}]}}", items.join(","))
}

const GOOD: &[(&str, &str, &str, &str)] = &[
    ("stele", "0.1.0", "local", ",\"root\":true"),
    ("alpha", "1.0.0", "crates.io", ",\"dependencies\":[]"),
    ("beta", "2.0.0", "git", ""),
    ("pm", "0.1.0", "crates.io", ",\"kind\":\"build\""),
    ("bdep", "0.3.0", "crates.io", ",\"kind\":\"build\""),
];

struct ProvFx {
    w: Work,
    meta: PathBuf,
}

impl ProvFx {
    fn new(name: &str) -> ProvFx {
        let w = Work::new(name, &["sh", "cat", "objcopy", "readelf", "cmp", "dd", "grep", "head", "od", "tr"]);
        let meta = w.root.join("metadata.json");
        fs::write(&meta, META).unwrap();
        ProvFx { w, meta }
    }

    /// A copy of a real ELF, with a `.dep-v0` section holding the
    /// zlib-compressed `json` when given; mtime pinned to the past.
    fn elf(&self, name: &str, json: Option<&str>) -> PathBuf {
        let p = self.w.root.join(name);
        fs::copy(sys_tool("true").unwrap(), &p).unwrap();
        if let Some(j) = json {
            let raw = self.w.root.join(format!("{name}.json"));
            let z = self.w.root.join(format!("{name}.z"));
            fs::write(&raw, j).unwrap();
            run_tool(
                "python3",
                &[
                    os("-c"),
                    os("import sys,zlib;open(sys.argv[2],'wb').write(zlib.compress(open(sys.argv[1],'rb').read()))"),
                    raw.as_os_str(),
                    z.as_os_str(),
                ],
                &self.w.root,
                None,
            );
            run_tool(
                "objcopy",
                &[os("--add-section"), OsStr::new(&format!(".dep-v0={}", z.display())), p.as_os_str()],
                &self.w.root,
                None,
            );
        }
        let f = fs::OpenOptions::new().write(true).open(&p).unwrap();
        f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000)).unwrap();
        p
    }

    /// Run the check and assert the binary's bytes and mtime did not move.
    fn check(&self, elf: &Path) -> Out {
        let bytes = fs::read(elf).unwrap();
        let mtime = fs::metadata(elf).unwrap().modified().unwrap();
        let out = self.w.run("check-provenance.py", &[os("--bin"), elf.as_os_str(), os("--metadata"), self.meta.as_os_str()]);
        assert_eq!(fs::read(elf).unwrap(), bytes, "B07-AC-3: the binary's bytes changed");
        assert_eq!(fs::metadata(elf).unwrap().modified().unwrap(), mtime, "B07-AC-3: the binary's mtime changed");
        out
    }
}

#[test]
fn b07_ac3_provenance_passes_on_a_matching_section_and_leaves_the_binary_alone() {
    let fx = ProvFx::new("ac3-pass");
    let elf = fx.elf("good", Some(&dep_json(GOOD)));
    fx.check(&elf).expect("PASS", "provenance", 0, "B07-AC-3 matching");
}

#[test]
fn b07_ac3_provenance_fails_on_an_elf_without_the_section_and_leaves_it_alone() {
    let fx = ProvFx::new("ac3-nosection");
    let elf = fx.elf("plain", None);
    let line = fx.check(&elf).expect("FAIL", "provenance", 1, "B07-AC-3 no section");
    assert!(line.contains(".dep-v0"), "B07-AC-3: the FAIL line must name the section: {line:?}");
}

#[test]
fn b07_ac3_provenance_fails_when_the_package_list_differs() {
    let fx = ProvFx::new("ac3-differs");
    let missing: Vec<_> = GOOD.iter().filter(|p| p.0 != "beta").cloned().collect();
    let mut extra: Vec<_> = GOOD.to_vec();
    extra.push(("gamma", "1.0.0", "crates.io", ""));
    let mut version: Vec<_> = GOOD.to_vec();
    version[1] = ("alpha", "1.0.1", "crates.io", "");
    for (n, pkgs, part) in [("missing", missing, "beta"), ("extra", extra, "gamma"), ("version", version, "alpha")] {
        let elf = fx.elf(n, Some(&dep_json(&pkgs)));
        let line = fx.check(&elf).expect("FAIL", "provenance", 1, &format!("B07-AC-3 {n}"));
        assert!(line.contains(part), "B07-AC-3 {n}: the FAIL line must name {part:?}: {line:?}");
    }
}

#[test]
fn b07_ac3_provenance_fails_on_a_section_that_is_not_zlib_json() {
    let fx = ProvFx::new("ac3-garbage");
    let elf = fx.w.root.join("garbage");
    fs::copy(sys_tool("true").unwrap(), &elf).unwrap();
    let junk = fx.w.root.join("junk");
    fs::write(&junk, "not zlib at all").unwrap();
    run_tool("objcopy", &[os("--add-section"), OsStr::new(&format!(".dep-v0={}", junk.display())), elf.as_os_str()], &fx.w.root, None);
    let line = fx.check(&elf).expect("FAIL", "provenance", 1, "B07-AC-3 garbage section");
    assert!(line.contains(".dep-v0"), "{line:?}");
}

// ---------------------------------------------------------------------------
// audit check fixtures

struct AuditFx {
    w: Work,
    db: PathBuf,
    cache: PathBuf,
    rev: String,
}

const STUB_CARGO: &str = r#"#!/bin/sh
# stub for `cargo audit --file <lock> --db <dir> --no-fetch`
[ "$1" = audit ] || { echo "stub cargo: unexpected: $*" >&2; exit 2; }
shift
lock=; db=
while [ $# -gt 0 ]; do
  case "$1" in --file) lock=$2; shift;; --db) db=$2; shift;; esac
  shift
done
[ -f "$lock" ] && [ -d "$db" ] || { echo "stub cargo: bad --file/--db" >&2; exit 2; }
status=0
for adv in "$db"/crates/*/RUSTSEC-*.md; do
  [ -f "$adv" ] || continue
  crate=$(basename "$(dirname "$adv")"); id=$(basename "$adv" .md)
  grep -q "^name = \"$crate\"" "$lock" || continue
  if grep -q 'informational = "unsound"' "$adv"; then
    echo "Crate:     $crate"; echo "Warning:   unsound"; echo "ID:        $id"
  else
    echo "Crate:     $crate"; echo "ID:        $id"; echo "error: 1 vulnerability found!"; status=1
  fi
done
exit $status
"#;

impl AuditFx {
    /// `advisories`: (crate, id, informational?) written into a git repo.
    fn new(name: &str, advisories: &[(&str, &str, bool)], with_cargo: bool) -> AuditFx {
        let w = Work::new(name, &["sh", "cat", "grep", "basename", "dirname", "git", "mkdir", "rm", "cp", "mv", "ls"]);
        let db = w.root.join("advisory-db-src");
        fs::create_dir_all(&db).unwrap();
        run_tool("git", &[os("init"), os("-q"), os("-b"), os("main")], &db, None);
        for (c, id, info) in advisories {
            let d = db.join("crates").join(c);
            fs::create_dir_all(&d).unwrap();
            let inf = if *info { "informational = \"unsound\"\n" } else { "" };
            fs::write(d.join(format!("{id}.md")), format!("```toml\n[advisory]\nid = \"{id}\"\npackage = \"{c}\"\n{inf}```\n")).unwrap();
        }
        fs::write(db.join("README"), "db\n").unwrap();
        run_tool("git", &[os("add"), os("-A")], &db, None);
        run_tool(
            "git",
            &[os("-c"), os("user.name=t"), os("-c"), os("user.email=t@example.invalid"), os("commit"), os("-q"), os("-m"), os("db")],
            &db,
            None,
        );
        let rev = run_tool("git", &[os("rev-parse"), os("HEAD")], &db, None);
        if with_cargo {
            write_exec(&w.bin.join("cargo"), STUB_CARGO);
        }
        let cache = w.root.join("cache");
        AuditFx { w, db, cache, rev }
    }

    fn lock(&self, name: &str, crates: &[&str]) -> PathBuf {
        let p = self.w.root.join(name);
        let mut t = String::from("version = 4\n\n[[package]]\nname = \"stele\"\nversion = \"0.1.0\"\n");
        for c in crates {
            t.push_str(&format!("\n[[package]]\nname = \"{c}\"\nversion = \"1.0.0\"\nsource = \"{REG}\"\nchecksum = \"{REG_SUM}\"\n"));
        }
        fs::write(&p, t).unwrap();
        p
    }

    fn check(&self, lock: &Path, db_url: &Path) -> Out {
        self.w.run(
            "check-audit.py",
            &[os("--lock"), lock.as_os_str(), os("--db-url"), db_url.as_os_str(), os("--cache"), self.cache.as_os_str()],
        )
    }
}

#[test]
fn b07_ac4_audit_is_pending_when_the_database_cannot_be_fetched() {
    let fx = AuditFx::new("ac4-nofetch", &[("vulncrate", "RUSTSEC-2099-0001", false)], true);
    let lock = fx.lock("vuln.lock", &["vulncrate"]);
    let missing = fx.w.root.join("no-such-db");
    fx.check(&lock, &missing).expect("PENDING", "audit", 3, "B07-AC-4 unfetchable db");
}

#[test]
fn b07_ac4_audit_fails_on_a_lock_with_a_known_vulnerability() {
    let fx = AuditFx::new("ac4-vuln", &[("vulncrate", "RUSTSEC-2099-0001", false)], true);
    let lock = fx.lock("vuln.lock", &["vulncrate", "cleancrate"]);
    let line = fx.check(&lock, &fx.db).expect("FAIL", "audit", 1, "B07-AC-4 vulnerable lock");
    assert!(line.contains("vulncrate"), "B07-AC-4: the FAIL line must name the package: {line:?}");
}

#[test]
fn b07_ac4_audit_passes_on_a_clean_lock_and_prints_the_database_revision() {
    let fx = AuditFx::new("ac4-clean", &[("vulncrate", "RUSTSEC-2099-0001", false)], true);
    let lock = fx.lock("clean.lock", &["cleancrate"]);
    let line = fx.check(&lock, &fx.db).expect("PASS", "audit", 0, "B07-AC-4 clean lock");
    assert!(line.contains(&fx.rev), "B07-AC-4: the PASS line must print the db revision {}: {line:?}", fx.rev);
}

#[test]
fn b07_ac4_audit_does_not_fail_on_an_informational_unsound_advisory() {
    let fx = AuditFx::new("ac4-unsound", &[("soundcrate", "RUSTSEC-2099-0002", true)], true);
    let lock = fx.lock("sound.lock", &["soundcrate"]);
    let out = fx.check(&lock, &fx.db);
    assert!(out.status().iter().all(|l| !l.starts_with("FAIL")), "B07-AC-4: unsound must not FAIL: {:#?}", out.lines);
    out.expect("PASS", "audit", 0, "B07-AC-4 unsound only");
}

#[test]
fn b07_ac4_audit_is_pending_when_cargo_audit_is_absent() {
    // no cargo at all on PATH: running it fails with "not found"
    let fx = AuditFx::new("ac4-nocargo", &[("vulncrate", "RUSTSEC-2099-0001", false)], false);
    let lock = fx.lock("vuln.lock", &["vulncrate"]);
    fx.check(&lock, &fx.db).expect("PENDING", "audit", 3, "B07-AC-4 no cargo");
}

#[test]
fn b07_ac4_audit_is_pending_when_cargo_has_no_audit_subcommand() {
    let fx = AuditFx::new("ac4-noaudit", &[("vulncrate", "RUSTSEC-2099-0001", false)], false);
    write_exec(&fx.w.bin.join("cargo"), "#!/bin/sh\necho \"error: no such command: \\`audit\\`\" >&2\nexit 101\n");
    let lock = fx.lock("vuln.lock", &["vulncrate"]);
    fx.check(&lock, &fx.db).expect("PENDING", "audit", 3, "B07-AC-4 no cargo-audit");
}

// ---------------------------------------------------------------------------
// B07-AC-5: accept.sh wires the three checks, each under its own A6 label.

#[test]
fn b07_ac5_accept_sh_prints_one_status_line_per_attestation_check_and_none_fails() {
    let s = Scratch::new("ac5-accept");
    s.ast("pub enum Node { Text }\n");
    s.audit_stub(3);
    for f in ["check-vendor.py", "check-provenance.py", "check-audit.py"] {
        let src = Work::script(f);
        if src.exists() {
            let dst = s.root.join("ci").join(f);
            fs::copy(&src, &dst).unwrap();
            fs::set_permissions(&dst, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let (lines, _code) = s.run(&[]);
    for label in ["A6 vendor:", "A6 provenance:", "A6 audit:"] {
        let hits = find(&lines, label);
        assert_eq!(hits.len(), 1, "B07-AC-5: want one {label} line in accept.sh output: {lines:#?}");
        assert!(!hits[0].starts_with("FAIL"), "B07-AC-5: {label} must not FAIL without artifacts: {:?}", hits[0]);
    }
}

// ---------------------------------------------------------------------------
// Review findings: ELF32, no bytecode writes, unlisted vendored files, the
// checksums file's source column, a missing checksums file.

impl ProvFx {
    /// A 32-bit i386 ELF built with system binutils (`as --32`, `ld -m
    /// elf_i386`), with a `.dep-v0` section holding the zlib-compressed `json`
    /// when given; mtime pinned to the past.
    fn elf32(&self, name: &str, json: Option<&str>) -> PathBuf {
        let p = self.w.root.join(name);
        let s = self.w.root.join(format!("{name}.s"));
        let o = self.w.root.join(format!("{name}.o"));
        fs::write(&s, ".globl _start\n.text\n_start:\n movl $1, %eax\n xorl %ebx, %ebx\n int $0x80\n").unwrap();
        run_tool("as", &[os("--32"), s.as_os_str(), os("-o"), o.as_os_str()], &self.w.root, None);
        run_tool("ld", &[os("-m"), os("elf_i386"), o.as_os_str(), os("-o"), p.as_os_str()], &self.w.root, None);
        if let Some(j) = json {
            let raw = self.w.root.join(format!("{name}.json"));
            let z = self.w.root.join(format!("{name}.z"));
            fs::write(&raw, j).unwrap();
            run_tool(
                "python3",
                &[
                    os("-c"),
                    os("import sys,zlib;open(sys.argv[2],'wb').write(zlib.compress(open(sys.argv[1],'rb').read()))"),
                    raw.as_os_str(),
                    z.as_os_str(),
                ],
                &self.w.root,
                None,
            );
            run_tool(
                "objcopy",
                &[os("--add-section"), OsStr::new(&format!(".dep-v0={}", z.display())), p.as_os_str()],
                &self.w.root,
                None,
            );
        }
        let f = fs::OpenOptions::new().write(true).open(&p).unwrap();
        f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000)).unwrap();
        p
    }
}

#[test]
fn b07_ac3_elf32_provenance_passes_on_a_matching_section_and_leaves_the_binary_alone() {
    let fx = ProvFx::new("ac3-elf32-pass");
    let elf = fx.elf32("good32", Some(&dep_json(GOOD)));
    fx.check(&elf).expect("PASS", "provenance", 0, "B07-AC-3 ELF32 matching");
}

#[test]
fn b07_ac3_elf32_provenance_fails_on_an_elf_without_the_section() {
    let fx = ProvFx::new("ac3-elf32-nosection");
    let elf = fx.elf32("plain32", None);
    let line = fx.check(&elf).expect("FAIL", "provenance", 1, "B07-AC-3 ELF32 no section");
    assert!(line.contains(".dep-v0"), "B07-AC-3 ELF32: the FAIL line must name the section: {line:?}");
}

#[test]
fn b07_ac3_elf32_provenance_fails_when_the_package_list_differs() {
    let fx = ProvFx::new("ac3-elf32-differs");
    let missing: Vec<_> = GOOD.iter().filter(|p| p.0 != "beta").cloned().collect();
    let elf = fx.elf32("missing32", Some(&dep_json(&missing)));
    let line = fx.check(&elf).expect("FAIL", "provenance", 1, "B07-AC-3 ELF32 differs");
    assert!(line.contains("beta"), "B07-AC-3 ELF32: the FAIL line must name \"beta\": {line:?}");
    assert!(!line.contains("no .dep-v0 section") && !line.contains("has no .dep-v0"), "B07-AC-3 ELF32: section not found: {line:?}");
}

fn dirs_named(root: &Path, name: &str, found: &mut Vec<PathBuf>) {
    if let Ok(rd) = fs::read_dir(root) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().map_or(false, |n| n == name) {
                    found.push(p.clone());
                }
                dirs_named(&p, name, found);
            }
        }
    }
}

#[test]
fn b07_ac3_provenance_check_writes_no_bytecode_cache() {
    let fx = ProvFx::new("ac3-nopycache");
    let tree = fx.w.root.join("tree");
    fs::create_dir_all(tree.join("ci")).unwrap();
    fs::create_dir_all(tree.join("tools")).unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::copy(repo.join("ci/check-provenance.py"), tree.join("ci/check-provenance.py")).unwrap();
    fs::copy(repo.join("tools/gen-attestations.py"), tree.join("tools/gen-attestations.py")).unwrap();
    let elf = fx.elf("good", Some(&dep_json(GOOD)));
    let out = Command::new(sys_tool("python3").expect("python3"))
        .arg("-I")
        .arg(tree.join("ci/check-provenance.py"))
        .args([os("--bin"), elf.as_os_str(), os("--metadata"), fx.meta.as_os_str()])
        .current_dir(&fx.w.root)
        .env_clear()
        .env("PATH", &fx.w.bin)
        .env("HOME", &fx.w.root)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "B07-AC-3: {}", String::from_utf8_lossy(&out.stdout));
    let mut found = Vec::new();
    dirs_named(&tree, "__pycache__", &mut found);
    assert!(found.is_empty(), "B07-AC-3: the check wrote bytecode into the tree: {found:?}");
}

#[test]
fn b07_ac2_git_package_fails_when_the_vendored_copy_has_an_unlisted_file() {
    let fx = VendorFx::new("ac2-unlisted");
    fs::write(fx.vendor.join("protolith-0.1.0/build.rs"), "fn main() {}\n").unwrap();
    fx.expect_fail("protolith", "B07-AC-2 vendored git copy with a file not in the files map");
}

#[test]
fn b07_ac1_registry_crate_fails_when_the_vendored_copy_has_an_unlisted_file() {
    let fx = VendorFx::new("ac1-unlisted");
    fs::write(fx.vendor.join("regcrate-1.0.0/build.rs"), "fn main() {}\n").unwrap();
    fx.expect_fail("regcrate", "B07-AC-1 vendored registry crate with a file not in the files map");
}

#[test]
fn b07_ac2_git_package_fails_when_the_checksums_file_records_another_source() {
    let fx = VendorFx::new("ac2-source");
    let other = "0123456789abcdef0123456789abcdef01234567";
    fs::write(
        &fx.sums,
        format!(
            "# name version source checksum\n\
protolith 0.1.0 {} {}\n\
stdcrate 0.2.0 {REG} {}\n",
            git_source(&format!("?rev={other}"), other),
            fx.git_sum,
            fx.std_sum
        ),
    )
    .unwrap();
    fx.expect_fail("protolith", "B07-AC-2 checksums file source differs from the lock");
}

#[test]
fn b07_ac1_vendor_check_fails_when_the_checksums_file_is_missing() {
    // a tree that needs no checksums entry at all (registry crate only), so only
    // the absent file itself can fail it
    let fx = VendorFx::new("ac1-nosums");
    fs::write(
        &fx.lock,
        format!(
            "version = 4\n\n[[package]]\nname = \"regcrate\"\nversion = \"1.0.0\"\nsource = \"{REG}\"\nchecksum = \"{REG_SUM}\"\n\n\
[[package]]\nname = \"stele\"\nversion = \"0.1.0\"\n"
        ),
    )
    .unwrap();
    fs::remove_dir_all(fx.vendor.join("protolith-0.1.0")).unwrap();
    fs::remove_dir_all(fx.vendor.join("stdcrate-0.2.0")).unwrap();
    fs::remove_file(&fx.sums).unwrap();
    fx.expect_fail("vendor-checksums.txt", "B07-AC-1 missing checksums file");
}

// ===========================================================================
// B07-AC-6 wiring: accept.sh --attest-only, exit-code reporting, metadata from
// the vendored tree, a vendored directory without a checksum file, and the
// workflow's structure (the CI run itself is recorded evidence).

const BIN_REL: &str = "target/i486-monolith-linux-musl/release/stele";

/// A scratch accept.sh whose three check scripts are stubs: each prints the
/// one-line output that goes with its exit code (nothing for other codes) and
/// exits with it. `python3` is the system one; `cargo` is a stub that records
/// its argv (one argument per line, `--` between calls) in `<root>/cargo.argv`
/// and answers `metadata` with `{}`. `ci/ensure-audit-tools.sh` leaves
/// `<root>/ensure.ran` when it runs. `src/dom/ast.rs` holds a `script` variant,
/// so a covenant check that ran would FAIL.
fn attest_scratch(name: &str, rcs: [i32; 3], with_bin: bool) -> Scratch {
    let s = Scratch::new(name);
    symlink(sys_tool("python3").expect("python3"), s.bin.join("python3")).unwrap();
    s.ast("pub enum Node { Script }\n");
    for (file, label, rc) in [
        ("check-vendor.py", "A6 vendor", rcs[0]),
        ("check-provenance.py", "A6 provenance", rcs[1]),
        ("check-audit.py", "A6 audit", rcs[2]),
    ] {
        let line = match rc {
            0 => format!("PASS {label}: stub"),
            1 => format!("FAIL {label}: stub part"),
            3 => format!("PENDING {label}: stub"),
            _ => String::new(),
        };
        let print = if line.is_empty() { String::new() } else { format!("print({line:?})\n") };
        write_exec(&s.root.join("ci").join(file), &format!("import sys\n{print}sys.exit({rc})\n"));
    }
    write_exec(
        &s.root.join("ci/ensure-audit-tools.sh"),
        "#!/bin/sh\n: > \"$(dirname \"$0\")/../ensure.ran\"\nexit 0\n",
    );
    let argv = s.root.join("cargo.argv");
    write_exec(
        &s.bin.join("cargo"),
        &format!(
            "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\" >> {p}; done\nprintf '%s\\n' -- >> {p}\n\
case \"$*\" in *metadata*) echo '{{}}' ;; esac\nexit 0\n",
            p = argv.display()
        ),
    );
    if with_bin {
        let b = s.root.join(BIN_REL);
        fs::create_dir_all(b.parent().unwrap()).unwrap();
        fs::write(b, "not an elf\n").unwrap();
    }
    s
}

fn a6_status_lines(lines: &[String]) -> Vec<&String> {
    lines
        .iter()
        .filter(|l| l.starts_with("PASS ") || l.starts_with("FAIL ") || l.starts_with("····"))
        .collect()
}

fn attest_only(name: &str, rcs: [i32; 3], want_accept: bool, ctx: &str) -> Vec<String> {
    let s = attest_scratch(name, rcs, true);
    let (lines, code) = s.run(&["--attest-only"]);
    let st = a6_status_lines(&lines);
    assert_eq!(st.len(), 3, "{ctx}: want exactly the three A6 status lines: {lines:#?}");
    for (l, label) in st.iter().zip(["A6 vendor:", "A6 provenance:", "A6 audit:"]) {
        assert!(l.contains(label), "{ctx}: want {label} in {l:?}: {lines:#?}");
    }
    for label in ["A1", "A2", "A3", "A4", "A5", "A5x", "A5z", "A7"] {
        assert!(
            !lines.iter().any(|l| l.contains(&format!("{label}:")) || l.contains(&format!("{label} "))),
            "{ctx}: --attest-only printed a {label} line: {lines:#?}"
        );
    }
    for other in ["A6a", "A6 covenant", "A6 audit tooling"] {
        assert!(find(&lines, other).is_empty(), "{ctx}: --attest-only printed a {other} line: {lines:#?}");
    }
    assert!(!s.root.join("ensure.ran").exists(), "{ctx}: --attest-only ran ci/ensure-audit-tools.sh");
    let last = lines.last().expect("no output");
    let want = if want_accept { "ACCEPT (--attest-only)" } else { "REJECT (--attest-only)" };
    assert!(last.starts_with(want), "{ctx}: last line {last:?}, want {want}: {lines:#?}");
    assert_eq!(code, if want_accept { 0 } else { 1 }, "{ctx}: exit code: {lines:#?}");
    lines
}

#[test]
fn b07_ac6_attest_only_accepts_when_the_three_checks_pass() {
    let lines = attest_only("ac6-ao-pass", [0, 0, 0], true, "B07-AC-6 all PASS");
    assert!(a6_status_lines(&lines).iter().all(|l| l.starts_with("PASS ")), "{lines:#?}");
}

#[test]
fn b07_ac6_attest_only_accepts_when_the_checks_are_pending() {
    let lines = attest_only("ac6-ao-pend", [3, 3, 3], true, "B07-AC-6 all PENDING");
    assert!(a6_status_lines(&lines).iter().all(|l| l.starts_with("····")), "{lines:#?}");
}

#[test]
fn b07_ac6_attest_only_rejects_when_the_vendor_check_fails() {
    attest_only("ac6-ao-fv", [1, 0, 0], false, "B07-AC-6 vendor FAIL");
}

#[test]
fn b07_ac6_attest_only_rejects_when_the_provenance_check_fails() {
    attest_only("ac6-ao-fp", [0, 1, 0], false, "B07-AC-6 provenance FAIL");
}

#[test]
fn b07_ac6_attest_only_rejects_when_the_audit_check_fails() {
    attest_only("ac6-ao-fa", [0, 0, 1], false, "B07-AC-6 audit FAIL");
}

#[test]
fn b07_ac6_accept_sh_maps_check_exit_codes_to_pass_fail_or_pending() {
    for (idx, label) in ["A6 vendor", "A6 provenance", "A6 audit"].iter().enumerate() {
        for rc in [0, 1, 3, 126, 127, 2, 4] {
            let mut rcs = [3, 3, 3];
            rcs[idx] = rc;
            let s = attest_scratch(&format!("ac6-rc{idx}-{rc}"), rcs, idx == 1);
            let (lines, _code) = s.run(&[]);
            let hits = find(&lines, &format!("{label}:"));
            assert_eq!(hits.len(), 1, "B07-AC-6: want one {label} line for exit {rc}: {lines:#?}");
            let l = hits[0];
            match rc {
                0 => assert!(l.starts_with("PASS "), "B07-AC-6: {label} exit 0 -> PASS, got {l:?}"),
                1 => assert!(l.starts_with("FAIL "), "B07-AC-6: {label} exit 1 -> FAIL, got {l:?}"),
                3 | 126 | 127 => assert!(l.starts_with("····"), "B07-AC-6: {label} exit {rc} -> PENDING, got {l:?}"),
                _ => {
                    assert!(
                        l.starts_with(&format!("FAIL A6 {}", &label[3..])) || l.starts_with("FAIL ") && l.contains(label),
                        "B07-AC-6: {label} exit {rc} -> FAIL, got {l:?}"
                    );
                    assert!(l.contains(&rc.to_string()), "B07-AC-6: the FAIL line must name exit {rc}: {l:?}");
                }
            }
        }
    }
}

#[test]
fn b07_ac6_provenance_metadata_reads_the_vendored_tree_when_it_has_a_config() {
    let s = attest_scratch("ac6-meta", [0, 0, 0], true);
    fs::create_dir_all(s.root.join("vendor")).unwrap();
    fs::write(s.root.join("vendor/cargo-config.toml"), "[source.crates-io]\nreplace-with = \"vendored-sources\"\n").unwrap();
    let _ = s.run(&["--attest-only"]);
    let argv = fs::read_to_string(s.root.join("cargo.argv")).expect("accept.sh never ran cargo");
    let calls: Vec<Vec<&str>> = argv
        .split("\n--\n")
        .map(|c| c.lines().filter(|l| *l != "--").collect::<Vec<_>>())
        .filter(|c| c.contains(&"metadata"))
        .collect();
    assert!(!calls.is_empty(), "B07-AC-6: no `cargo metadata` call: {argv:?}");
    for c in &calls {
        assert!(
            c.windows(2).any(|w| w == ["--config", "vendor/cargo-config.toml"]),
            "B07-AC-6: cargo metadata must get `--config vendor/cargo-config.toml`: {c:?}"
        );
    }
}

#[test]
fn b07_ac6_provenance_metadata_has_no_config_without_a_vendored_tree() {
    let s = attest_scratch("ac6-nometa", [0, 0, 0], true);
    let _ = s.run(&["--attest-only"]);
    let argv = fs::read_to_string(s.root.join("cargo.argv")).expect("accept.sh never ran cargo");
    assert!(argv.lines().any(|l| l == "metadata"), "B07-AC-6: no `cargo metadata` call: {argv:?}");
    assert!(!argv.lines().any(|l| l == "--config"), "B07-AC-6: --config without vendor/cargo-config.toml: {argv:?}");
}

#[test]
fn b07_ac1_vendor_check_fails_on_a_vendored_directory_without_a_checksum_file() {
    let fx = VendorFx::new("ac1-nocksum");
    let d = fx.vendor.join("sneaky-9.9.9");
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("Cargo.toml"), "[package]\nname = \"sneaky\"\n").unwrap();
    fx.expect_fail("sneaky-9.9.9", "B07-AC-1 directory without .cargo-checksum.json");
}

#[test]
fn b07_ac1_vendor_check_ignores_hidden_directories() {
    let fx = VendorFx::new("ac1-hidden");
    fs::create_dir_all(fx.vendor.join(".hidden")).unwrap();
    fx.check().expect("PASS", "vendor", 0, "B07-AC-1 hidden directory");
}

// --- the workflow, read as text -------------------------------------------

fn wf_lines() -> Vec<String> {
    let p = concat!(env!("CARGO_MANIFEST_DIR"), "/.github/workflows/m0-acceptance.yml");
    fs::read_to_string(p)
        .expect("read m0-acceptance.yml")
        .lines()
        .filter(|l| !l.trim_start().starts_with('#') && !l.trim().is_empty())
        .map(|l| l.to_string())
        .collect()
}

fn wf_indent(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

/// The `build` job: (job-level lines before `steps:`, steps as joined text).
fn wf_build() -> (String, Vec<String>) {
    let lines = wf_lines();
    let jobs = lines.iter().position(|l| l.trim_end() == "jobs:").expect("jobs:");
    let body: Vec<&String> = lines[jobs + 1..].iter().take_while(|l| wf_indent(l) > 0).collect();
    let start = body.iter().position(|l| wf_indent(l) == 2 && l.trim() == "build:").expect("job build");
    let job: Vec<&String> = body[start + 1..].iter().take_while(|l| wf_indent(l) > 2).cloned().collect();
    let steps_at = job.iter().position(|l| l.trim_end() == "    steps:").expect("steps:");
    let head = job[..steps_at].iter().map(|l| l.as_str()).collect::<Vec<_>>().join("\n");
    let mut steps: Vec<String> = Vec::new();
    for l in &job[steps_at + 1..] {
        if wf_indent(l) == 6 && l.trim_start().starts_with("- ") {
            steps.push(l.to_string());
        } else if let Some(cur) = steps.last_mut() {
            cur.push('\n');
            cur.push_str(l);
        }
    }
    (head, steps)
}

fn wf_i486(steps: &[String]) -> usize {
    let hits: Vec<usize> = (0..steps.len())
        .filter(|&i| steps[i].contains("cargo build --release") && steps[i].contains("i486-monolith-linux-musl.json"))
        .collect();
    assert_eq!(hits.len(), 1, "B07-AC-6: want exactly one i486 build step, found {}", hits.len());
    hits[0]
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn never_ignores_failure(step: &str, ctx: &str) {
    assert!(!step.contains("|| true"), "{ctx}: the step must not swallow a failure with `|| true`:\n{step}");
    assert!(!step.contains("continue-on-error"), "{ctx}: the step must not set continue-on-error:\n{step}");
}

#[test]
fn b07_ac6_workflow_vendors_before_the_i486_build() {
    let (_, steps) = wf_build();
    let b = wf_i486(&steps);
    let i = (0..steps.len()).find(|&i| steps[i].contains("ci/vendor.sh")).expect("B07-AC-6: no build step runs ci/vendor.sh");
    assert!(i < b, "B07-AC-6: ci/vendor.sh (step {i}) must run before the i486 build (step {b})");
    never_ignores_failure(&steps[i], "B07-AC-6 vendor");
}

#[test]
fn b07_ac6_workflow_bootstraps_the_audit_tools_before_the_i486_build_and_fails_on_error() {
    let (_, steps) = wf_build();
    let b = wf_i486(&steps);
    let i = (0..steps.len())
        .find(|&i| steps[i].contains("ci/ensure-audit-tools.sh"))
        .expect("B07-AC-6: no build step runs ci/ensure-audit-tools.sh");
    assert!(i < b, "B07-AC-6: ensure-audit-tools (step {i}) must run before the i486 build (step {b})");
    let t = &steps[i];
    let env_one = t.contains("STELE_BOOTSTRAP_AUDIT_TOOLS=1")
        || t.lines().any(|l| {
            let l = l.trim();
            l.starts_with("STELE_BOOTSTRAP_AUDIT_TOOLS:")
                && matches!(l["STELE_BOOTSTRAP_AUDIT_TOOLS:".len()..].trim(), "1" | "\"1\"" | "'1'")
        });
    assert!(env_one, "B07-AC-6: the step must set STELE_BOOTSTRAP_AUDIT_TOOLS=1:\n{t}");
    assert!(t.contains("set -e"), "B07-AC-6: the run block must `set -e` so a non-zero exit fails the job:\n{t}");
    never_ignores_failure(t, "B07-AC-6 audit tools");
}

#[test]
fn b07_ac6_workflow_builds_i486_through_cargo_auditable_offline_from_the_vendor_tree() {
    let (_, steps) = wf_build();
    let t = &steps[wf_i486(&steps)];
    let flat = squash(t);
    let def = "cargo() { command cargo auditable \"$@\"; }";
    let def_at = flat.find(def).unwrap_or_else(|| panic!("B07-AC-6: the i486 step must define `{def}`:\n{t}"));
    let build_at = flat.find("cargo build --release").unwrap();
    assert!(def_at < build_at, "B07-AC-6: the cargo() function must be defined before `cargo build --release`:\n{t}");
    let ls: Vec<&str> = t.lines().collect();
    let at = ls.iter().position(|l| l.contains("cargo build --release")).unwrap();
    let mut cmd = String::new();
    for (k, l) in ls[at..].iter().enumerate() {
        cmd.push_str(l.trim_end_matches('\\'));
        cmd.push(' ');
        if !l.trim_end().ends_with('\\') || k > 20 {
            break;
        }
    }
    let cmd = squash(&cmd);
    for want in ["--offline", "--locked", "--config vendor/cargo-config.toml"] {
        assert!(cmd.contains(want), "B07-AC-6: the build command must pass {want}: {cmd:?}");
    }
}

#[test]
fn b07_ac6_workflow_prints_the_dep_v0_size_and_fails_when_the_section_is_absent() {
    let (_, steps) = wf_build();
    let b = wf_i486(&steps);
    let i = (b + 1..steps.len())
        .find(|&i| steps[i].contains(".dep-v0"))
        .expect("B07-AC-6: no step after the i486 build mentions .dep-v0");
    let t = &steps[i];
    never_ignores_failure(t, "B07-AC-6 .dep-v0 size");
    assert!(
        ["wc -c", "size", "stat ", "readelf", "ls -l"].iter().any(|k| t.contains(k)),
        "B07-AC-6: the step must print the section's size:\n{t}"
    );
    assert!(
        ["exit 1", "exit 2", "test -s", "[ -s ", "[[ -s "].iter().any(|k| t.contains(k)),
        "B07-AC-6: the step must fail when the section is absent:\n{t}"
    );
}

#[test]
fn b07_ac6_workflow_runs_accept_attest_only_after_the_i486_build() {
    let (head, steps) = wf_build();
    assert!(!head.contains("continue-on-error"), "B07-AC-6: the build job must not continue on error:\n{head}");
    let b = wf_i486(&steps);
    let i = (b + 1..steps.len())
        .find(|&i| steps[i].contains("./accept.sh --attest-only"))
        .expect("B07-AC-6: no step after the i486 build runs ./accept.sh --attest-only");
    never_ignores_failure(&steps[i], "B07-AC-6 attest-only");
}

// ===========================================================================
// B07-AC-6, CI run 47737990603: cargo-auditable asks `$RUSTC` for the custom
// target's cfg without -Zunstable-options, which the pinned nightly refuses.
// ci/rustc-unstable-options.sh is the shim that adds it; the i486 step exports
// RUSTC to it. Also: accept.sh's header documents the canonical build, and the
// unexpected-exit line carries no `...` placeholder.

fn shim_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("ci/rustc-unstable-options.sh")
}

/// Run the shim with a stub `rustc` first on a controlled PATH; the stub records
/// its argv (one per line) and exits with `rc`. Returns (recorded argv, exit code).
fn run_shim(name: &str, args: &[&str], rc: i32, real_rustc_env: bool) -> (Vec<String>, i32) {
    let s = Scratch::new(name);
    let rec = s.root.join("rustc.argv");
    let body = format!("#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\" >> {}; done\nexit {rc}\n", rec.display());
    write_exec(&s.bin.join("rustc"), &body);
    let mut cmd = Command::new(shim_path());
    cmd.args(args).current_dir(&s.root).env_clear().env("PATH", &s.bin).env("HOME", &s.root);
    if real_rustc_env {
        let other = s.root.join("other-rustc");
        write_exec(&other, &body);
        cmd.env("STELE_REAL_RUSTC", &other);
    }
    let out = cmd.output().unwrap_or_else(|e| panic!("B07-AC-6: cannot run {}: {e}", shim_path().display()));
    let argv = fs::read_to_string(&rec).unwrap_or_default().lines().map(|l| l.to_string()).collect();
    (argv, out.status.code().expect("shim killed by a signal"))
}

#[test]
fn b07_ac6_shim_runs_rustc_with_unstable_options_first_and_the_args_in_order() {
    let (argv, _) = run_shim("shim-order", &["--print=cfg", "--target=/x/y.json"], 0, false);
    assert_eq!(argv, ["-Zunstable-options", "--print=cfg", "--target=/x/y.json"], "B07-AC-6: rustc argv");
}

#[test]
fn b07_ac6_shim_passes_arguments_with_spaces_unchanged() {
    let (argv, _) = run_shim("shim-space", &["--cfg", "a b", "--target=/x y/z.json", "-Cfoo=bar baz"], 0, false);
    assert_eq!(
        argv,
        ["-Zunstable-options", "--cfg", "a b", "--target=/x y/z.json", "-Cfoo=bar baz"],
        "B07-AC-6: arguments with spaces must survive"
    );
}

#[test]
fn b07_ac6_shim_propagates_the_exit_status_of_rustc() {
    let (argv, code) = run_shim("shim-rc", &["--version"], 7, false);
    assert_eq!(argv.first().map(String::as_str), Some("-Zunstable-options"), "B07-AC-6: rustc was not run: {argv:?}");
    assert_eq!(code, 7, "B07-AC-6: the shim must exit with rustc's status");
}

#[test]
fn b07_ac6_shim_runs_stele_real_rustc_when_set() {
    let (argv, code) = run_shim("shim-real", &["-V"], 5, true);
    assert_eq!(argv, ["-Zunstable-options", "-V"], "B07-AC-6: STELE_REAL_RUSTC rustc argv");
    assert_eq!(code, 5, "B07-AC-6: exit status through STELE_REAL_RUSTC");
}

#[test]
fn b07_ac6_workflow_exports_rustc_as_the_shim_before_the_i486_build() {
    let (_, steps) = wf_build();
    let t = &steps[wf_i486(&steps)];
    let ls: Vec<&str> = t.lines().collect();
    let build_at = ls.iter().position(|l| l.contains("cargo build --release")).unwrap();
    let exp = ls[..build_at]
        .iter()
        .position(|l| {
            let v = l.trim().strip_prefix("export RUSTC=").map(|v| v.trim_matches(|c| c == '"' || c == '\'').to_string());
            matches!(v, Some(v) if v.ends_with("ci/rustc-unstable-options.sh") && !v.starts_with("ci/") && !v.starts_with("./"))
        })
        .unwrap_or_else(|| {
            panic!("B07-AC-6: the i486 step must `export RUSTC=<absolute path>/ci/rustc-unstable-options.sh` before `cargo build --release`:\n{t}")
        });
    assert!(exp < build_at);
}

#[test]
fn b07_ac6_accept_sh_header_documents_the_vendored_auditable_offline_build() {
    let text = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/accept.sh")).unwrap();
    let end = text.find("set -uo pipefail").expect("set -uo pipefail");
    let header = &text[..end];
    for want in ["ci/vendor.sh", "cargo auditable build", "--offline", "--config vendor/cargo-config.toml", "ci/rustc-unstable-options.sh"] {
        assert!(header.contains(want), "B07-AC-6: accept.sh's header must mention {want:?}");
    }
}

#[test]
fn b07_ac6_unexpected_exit_line_has_no_placeholder() {
    for (idx, label) in ["A6 vendor", "A6 provenance", "A6 audit"].iter().enumerate() {
        let mut rcs = [3, 3, 3];
        rcs[idx] = 2;
        let s = attest_scratch(&format!("ac6-nophold{idx}"), rcs, idx == 1);
        let (lines, _) = s.run(&[]);
        let hits = find(&lines, &format!("FAIL {label}:"));
        assert_eq!(hits.len(), 1, "B07-AC-6: want one FAIL {label} line for exit 2: {lines:#?}");
        let l = hits[0];
        assert!(!l.contains("..."), "B07-AC-6: the unexpected-exit line has a `...` placeholder: {l:?}");
        assert!(l.contains("exit 2") || l.contains(" 2"), "B07-AC-6: must name exit code 2: {l:?}");
        assert!(l.contains("unexpected"), "B07-AC-6: must say the check exited unexpectedly: {l:?}");
    }
}
