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
