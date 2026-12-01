//! Pins B02-AC-12: `ci/ensure-audit-tools.sh` exit codes and bootstrap opt-in.
//!
//! The script runs with a fully controlled environment: `PATH` is one scratch
//! directory holding stub executables (plus `head`, linked from the system), so
//! no real `cargo`, `cargo-audit` or `cargo-auditable` is ever reached. Stubs use
//! only shell builtins and absolute paths to system tools resolved in Rust.

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

fn sys_tool(name: &str) -> String {
    for dir in ["/usr/bin", "/bin"] {
        let p = Path::new(dir).join(name);
        if p.exists() {
            return p.to_string_lossy().into_owned();
        }
    }
    panic!("system tool {name} not found");
}

struct Scratch {
    root: PathBuf,
    bin: PathBuf,
    home: PathBuf,
    cargo_home: PathBuf,
    calls: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Scratch {
        let root = std::env::temp_dir()
            .join("B05")
            .join(format!("{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let bin = root.join("bin");
        let home = root.join("home");
        let cargo_home = root.join("cargo-home");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(cargo_home.join("bin")).unwrap();
        symlink(sys_tool("head"), bin.join("head")).unwrap();
        let calls = root.join("calls.log");
        Scratch { root, bin, home, cargo_home, calls }
    }

    fn write_exec(path: &Path, body: &str) {
        fs::write(path, body).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn stub_tool(&self, dir: &Path, name: &str) {
        Self::write_exec(&dir.join(name), "#!/bin/sh\necho \"$0 0.0.0\"\n");
    }

    /// A `cargo` stub that records argv (one line per call); `install` calls
    /// either all fail or all succeed, writing the tool into $CARGO_HOME/bin.
    fn stub_cargo(&self, installs_succeed: bool) {
        let succeed = if installs_succeed {
            // $CARGO_HOME/bin exists (made by Scratch::new); only builtins plus
            // an absolute chmod, since PATH holds nothing else.
            let chmod = sys_tool("chmod");
            format!(
                "printf '#!/bin/sh\\necho 0.0.0\\n' > \"$CARGO_HOME/bin/$2\"\n\
                 '{chmod}' 755 \"$CARGO_HOME/bin/$2\" || exit 102\n\
                 exit 0\n"
            )
        } else {
            "exit 101\n".to_string()
        };
        let body = format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\n[ \"$1\" = install ] || exit 0\n{}",
            self.calls.display(),
            succeed
        );
        Self::write_exec(&self.bin.join("cargo"), &body);
    }

    fn run(&self, bootstrap: Option<&str>) -> i32 {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("ci/ensure-audit-tools.sh");
        let bash = ["/usr/bin/bash", "/bin/bash"]
            .iter()
            .find(|p| Path::new(p).exists())
            .expect("system bash");
        let mut cmd = Command::new(bash);
        cmd.arg(script)
            .env_clear()
            .env("PATH", &self.bin)
            .env("HOME", &self.home)
            .env("CARGO_HOME", &self.cargo_home);
        if let Some(v) = bootstrap {
            cmd.env("STELE_BOOTSTRAP_AUDIT_TOOLS", v);
        }
        let out = cmd.output().expect("run ensure-audit-tools.sh");
        out.status.code().expect("script exited by signal")
    }

    fn calls(&self) -> Vec<String> {
        fs::read_to_string(&self.calls)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn installs(&self) -> Vec<String> {
        self.calls().into_iter().filter(|l| l.starts_with("install")).collect()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// B02-AC-12: both tools on PATH -> exit 0 (bootstrap not requested).
#[test]
fn b02_ac12_both_tools_present_exits_0() {
    let s = Scratch::new("present");
    s.stub_tool(&s.bin, "cargo-audit");
    s.stub_tool(&s.bin, "cargo-auditable");
    s.stub_cargo(true);
    assert_eq!(s.run(None), 0, "B02-AC-12: both tools on PATH exits 0");
    assert!(s.installs().is_empty(), "B02-AC-12: nothing installed when present");
}

/// B02-AC-12: tools absent, bootstrap not requested -> exit 3, no install.
#[test]
fn b02_ac12_absent_without_opt_in_exits_3_and_installs_nothing() {
    let s = Scratch::new("no-optin");
    s.stub_cargo(true);
    assert_eq!(s.run(None), 3, "B02-AC-12: absent, no opt-in exits 3");
    assert!(s.installs().is_empty(), "B02-AC-12: no install without opt-in: {:?}", s.calls());
}

/// B02-AC-12: opt-in value other than 1 does not bootstrap.
#[test]
fn b02_ac12_opt_in_other_than_one_installs_nothing() {
    let s = Scratch::new("optin-zero");
    s.stub_cargo(true);
    assert_eq!(s.run(Some("0")), 3, "B02-AC-12: opt-in 0 exits 3");
    assert!(s.installs().is_empty(), "B02-AC-12: no install with opt-in 0: {:?}", s.calls());
}

/// B02-AC-12: tools absent, bootstrap requested, no cargo -> exit 3.
#[test]
fn b02_ac12_absent_opt_in_without_cargo_exits_3() {
    let s = Scratch::new("no-cargo");
    assert_eq!(s.run(Some("1")), 3, "B02-AC-12: no cargo exits 3");
}

/// B02-AC-12: bootstrap requested, every install fails -> exit 3.
#[test]
fn b02_ac12_failed_install_exits_3() {
    let s = Scratch::new("install-fails");
    s.stub_cargo(false);
    assert_eq!(s.run(Some("1")), 3, "B02-AC-12: failed install exits 3");
    assert!(!s.installs().is_empty(), "B02-AC-12: an install was attempted");
}

/// B02-AC-12: bootstrap requested, installs succeed -> exit 0, pinned versions.
#[test]
fn b02_ac12_successful_install_uses_pinned_versions_and_exits_0() {
    let s = Scratch::new("install-ok");
    s.stub_cargo(true);
    assert_eq!(s.run(Some("1")), 0, "B02-AC-12: successful install exits 0");
    for t in ["cargo-auditable", "cargo-audit"] {
        let mode = fs::metadata(s.cargo_home.join("bin").join(t))
            .unwrap_or_else(|e| panic!("B02-AC-12: {t} not installed: {e}"))
            .permissions()
            .mode();
        assert!(mode & 0o111 != 0, "B02-AC-12: installed {t} is executable (mode {mode:o})");
    }
    let installs = s.installs();
    for want in [
        "install cargo-auditable --version 0.7.6 --locked",
        "install cargo-audit --version 0.22.2 --locked",
    ] {
        assert!(
            installs.iter().any(|l| l == want),
            "B02-AC-12: missing `{want}` in {installs:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// B05: the cargo-audit fallback asks only for features cargo-audit has.
// ---------------------------------------------------------------------------

/// Which `cargo install` calls the B05 stub fails.
#[derive(Clone, Copy)]
enum Fails {
    /// every install
    All,
    /// every `cargo-audit` install (cargo-auditable installs succeed)
    AllAudit,
    /// only the default `cargo-audit` install (no feature flags); any install
    /// naming a feature outside binary-scanning/default/fix fails as real cargo
    /// does ("does not contain this feature", exit 101); the rest succeed
    DefaultAudit,
}

impl Scratch {
    fn stub_cargo_b05(&self, fails: Fails) {
        let chmod = sys_tool("chmod");
        let mode = match fails {
            Fails::All => "exit 101\n".to_string(),
            Fails::AllAudit => "[ \"$2\" = cargo-audit ] && exit 101\n".to_string(),
            Fails::DefaultAudit => "\
prev=''\n\
for a in \"$@\"; do\n\
  case \"$a\" in --features=*) v=\"${a#--features=}\" ;; *) v='' ;; esac\n\
  [ \"$prev\" = --features ] && v=\"$a\"\n\
  if [ -n \"$v\" ]; then\n\
    IFS=,\n\
    for f in $v; do\n\
      case \"$f\" in binary-scanning|default|fix) ;; *) exit 101 ;; esac\n\
    done\n\
    unset IFS\n\
  fi\n\
  v=''\n\
  prev=\"$a\"\n\
done\n\
if [ \"$2\" = cargo-audit ]; then\n\
  case \"$*\" in *--features*|*--no-default-features*) ;; *) exit 101 ;; esac\n\
fi\n"
                .to_string(),
        };
        let body = format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\n[ \"$1\" = install ] || exit 0\n{}\
             printf '#!/bin/sh\\necho 0.0.0\\n' > \"$CARGO_HOME/bin/$2\"\n\
             '{chmod}' 755 \"$CARGO_HOME/bin/$2\" || exit 102\n\
             exit 0\n",
            self.calls.display(),
            mode
        );
        Self::write_exec(&self.bin.join("cargo"), &body);
    }

    /// Exit code and combined stdout+stderr.
    fn run_full(&self, bootstrap: Option<&str>) -> (i32, String) {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("ci/ensure-audit-tools.sh");
        let bash = ["/usr/bin/bash", "/bin/bash"]
            .iter()
            .find(|p| Path::new(p).exists())
            .expect("system bash");
        let mut cmd = Command::new(bash);
        cmd.arg(script)
            .env_clear()
            .env("PATH", &self.bin)
            .env("HOME", &self.home)
            .env("CARGO_HOME", &self.cargo_home);
        if let Some(v) = bootstrap {
            cmd.env("STELE_BOOTSTRAP_AUDIT_TOOLS", v);
        }
        let out = cmd.output().expect("run ensure-audit-tools.sh");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.code().expect("script exited by signal"), text)
    }

    fn audit_installs(&self) -> Vec<String> {
        self.installs()
            .into_iter()
            .filter(|l| l.split_whitespace().nth(1) == Some("cargo-audit"))
            .collect()
    }
}

/// Features named by an install call (`--features X` and `--features=X`).
fn features_of(call: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut prev = "";
    for a in call.split_whitespace() {
        let v = if prev == "--features" {
            Some(a)
        } else {
            a.strip_prefix("--features=")
        };
        if let Some(v) = v {
            out.extend(v.split(',').filter(|f| !f.is_empty()).map(str::to_string));
        }
        prev = a;
    }
    out
}

fn assert_only_allowed_features(s: &Scratch, id: &str) {
    for call in s.installs() {
        assert!(
            !call.contains("vendored-openssl"),
            "{id}: install asks for vendored-openssl: `{call}`"
        );
        for f in features_of(&call) {
            assert!(
                ["binary-scanning", "default", "fix"].contains(&f.as_str()),
                "{id}: install asks for feature `{f}` outside binary-scanning/default/fix: `{call}`"
            );
        }
    }
}

/// B05-AC-1: default cargo-audit install fails -> no recorded install asks
/// for vendored-openssl or a feature outside binary-scanning/default/fix.
#[test]
fn b05_ac1_failed_default_install_asks_only_allowed_features() {
    let s = Scratch::new("b05-ac1-default-fails");
    s.stub_cargo_b05(Fails::DefaultAudit);
    let _ = s.run_full(Some("1"));
    assert!(
        !s.audit_installs().is_empty(),
        "B05-AC-1: a cargo-audit install was attempted: {:?}",
        s.calls()
    );
    assert_only_allowed_features(&s, "B05-AC-1");
}

/// B05-AC-1: same check when every install fails.
#[test]
fn b05_ac1_all_installs_fail_asks_only_allowed_features() {
    let s = Scratch::new("b05-ac1-all-fail");
    s.stub_cargo_b05(Fails::All);
    let _ = s.run_full(Some("1"));
    assert_only_allowed_features(&s, "B05-AC-1");
}

/// B05-AC-1: same check when only cargo-audit installs fail (so the script
/// reaches every cargo-audit attempt, fallback included).
#[test]
fn b05_ac1_all_audit_installs_fail_asks_only_allowed_features() {
    let s = Scratch::new("b05-ac1-audit-fails");
    s.stub_cargo_b05(Fails::AllAudit);
    let _ = s.run_full(Some("1"));
    assert!(
        !s.audit_installs().is_empty(),
        "B05-AC-1: a cargo-audit install was attempted: {:?}",
        s.calls()
    );
    assert_only_allowed_features(&s, "B05-AC-1");
}

/// B05-AC-2: default install fails and no working fallback exists -> exit 3
/// with a message naming cargo-audit (not just cargo-auditable).
#[test]
fn b05_ac2_no_working_fallback_exits_3_naming_cargo_audit() {
    let s = Scratch::new("b05-ac2-no-fallback");
    s.stub_cargo_b05(Fails::AllAudit);
    let (code, text) = s.run_full(Some("1"));
    assert_eq!(code, 3, "B05-AC-2: exit 3 when cargo-audit cannot be installed: {text}");
    assert!(
        text.replace("cargo-auditable", "").contains("cargo-audit"),
        "B05-AC-2: message names cargo-audit: {text}"
    );
}

/// B05-AC-2: every install fails -> exit 3 with a message naming a tool.
#[test]
fn b05_ac2_all_installs_fail_exits_3_naming_the_tool() {
    let s = Scratch::new("b05-ac2-all-fail");
    s.stub_cargo_b05(Fails::All);
    let (code, text) = s.run_full(Some("1"));
    assert_eq!(code, 3, "B05-AC-2: exit 3 when every install fails: {text}");
    assert!(text.contains("cargo-audit"), "B05-AC-2: message names the tool: {text}");
}

/// B05-AC-2: default cargo-audit install fails, other installs (a kept
/// fallback with allowed features) succeed -> exit 0 if a fallback was tried,
/// exit 3 naming cargo-audit if the fallback was removed.
#[test]
fn b05_ac2_kept_fallback_succeeds_or_removed_fallback_exits_3() {
    let s = Scratch::new("b05-ac2-fallback");
    s.stub_cargo_b05(Fails::DefaultAudit);
    let (code, text) = s.run_full(Some("1"));
    let audit = s.audit_installs();
    if audit.len() > 1 {
        assert_eq!(code, 0, "B05-AC-2: a kept fallback that succeeds exits 0: {audit:?} {text}");
    } else {
        assert_eq!(code, 3, "B05-AC-2: no fallback and default failed exits 3: {text}");
        assert!(
            text.replace("cargo-auditable", "").contains("cargo-audit"),
            "B05-AC-2: message names cargo-audit: {text}"
        );
    }
}

/// B05-AC-3: both tools on PATH, bootstrap requested -> exit 0, no install.
#[test]
fn b05_ac3_both_present_bootstrap_1_calls_no_install() {
    let s = Scratch::new("b05-ac3-boot1");
    s.stub_tool(&s.bin, "cargo-audit");
    s.stub_tool(&s.bin, "cargo-auditable");
    s.stub_cargo_b05(Fails::All);
    let (code, text) = s.run_full(Some("1"));
    assert_eq!(code, 0, "B05-AC-3: exit 0 with both tools present: {text}");
    assert!(s.installs().is_empty(), "B05-AC-3: no cargo install: {:?}", s.calls());
}

/// B05-AC-3: both tools on PATH, bootstrap unset -> exit 0, no install.
#[test]
fn b05_ac3_both_present_bootstrap_unset_calls_no_install() {
    let s = Scratch::new("b05-ac3-unset");
    s.stub_tool(&s.bin, "cargo-audit");
    s.stub_tool(&s.bin, "cargo-auditable");
    s.stub_cargo_b05(Fails::All);
    let (code, text) = s.run_full(None);
    assert_eq!(code, 0, "B05-AC-3: exit 0 with both tools present: {text}");
    assert!(s.installs().is_empty(), "B05-AC-3: no cargo install: {:?}", s.calls());
}

// ---------------------------------------------------------------------------
// B05-AC-2, message clause: the failure message is on STDERR and names the tool.
// ---------------------------------------------------------------------------

impl Scratch {
    /// Exit code and stderr alone (progress lines on stdout name the tools too).
    fn run_stderr(&self, bootstrap: Option<&str>) -> (i32, String) {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("ci/ensure-audit-tools.sh");
        let bash = ["/usr/bin/bash", "/bin/bash"]
            .iter()
            .find(|p| Path::new(p).exists())
            .expect("system bash");
        let mut cmd = Command::new(bash);
        cmd.arg(script)
            .env_clear()
            .env("PATH", &self.bin)
            .env("HOME", &self.home)
            .env("CARGO_HOME", &self.cargo_home);
        if let Some(v) = bootstrap {
            cmd.env("STELE_BOOTSTRAP_AUDIT_TOOLS", v);
        }
        let out = cmd.output().expect("run ensure-audit-tools.sh");
        (
            out.status.code().expect("script exited by signal"),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }
}

/// B05-AC-2: cargo-audit cannot be installed -> exit 3, stderr names cargo-audit.
#[test]
fn b05_ac2_stderr_all_audit_fail_names_cargo_audit() {
    let s = Scratch::new("b05-ac2-stderr-allaudit");
    s.stub_cargo_b05(Fails::AllAudit);
    let (code, err) = s.run_stderr(Some("1"));
    assert_eq!(code, 3, "B05-AC-2: exit 3: {err}");
    assert!(
        err.replace("cargo-auditable", "").contains("cargo-audit"),
        "B05-AC-2: stderr names cargo-audit: {err:?}"
    );
}

/// B05-AC-2: default cargo-audit install fails -> stderr names cargo-audit
/// (unless a kept fallback was tried and succeeded, then exit 0).
#[test]
fn b05_ac2_stderr_default_audit_fail_names_cargo_audit() {
    let s = Scratch::new("b05-ac2-stderr-default");
    s.stub_cargo_b05(Fails::DefaultAudit);
    let (code, err) = s.run_stderr(Some("1"));
    if s.audit_installs().len() > 1 && code == 0 {
        return;
    }
    assert_eq!(code, 3, "B05-AC-2: exit 3: {err}");
    assert!(
        err.replace("cargo-auditable", "").contains("cargo-audit"),
        "B05-AC-2: stderr names cargo-audit: {err:?}"
    );
}

/// B05-AC-2: every install fails -> exit 3, stderr names cargo-auditable
/// (the tool that failed first).
#[test]
fn b05_ac2_stderr_all_fail_names_first_tool() {
    let s = Scratch::new("b05-ac2-stderr-all");
    s.stub_cargo_b05(Fails::All);
    let (code, err) = s.run_stderr(Some("1"));
    assert_eq!(code, 3, "B05-AC-2: exit 3: {err}");
    assert!(err.contains("cargo-auditable"), "B05-AC-2: stderr names cargo-auditable: {err:?}");
}
