//! B04: A1's check (`ci/a1-elf-check.sh <path>`) decides from the ELF header bytes,
//! independently of how `file` words its output, and with `file` absent from PATH.
//! Also B04-AC-7: every workflow job runs on `ubuntu-26.04`.
//!
//! Std only. Scratch directories live under the temp dir, are named `stele-B04-a1-<pid>-<case>`
//! and are removed on drop.

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

const PASS_LINE: &str = "A1: statically linked, i386-class ELF";

const PT_LOAD: u32 = 1;
const PT_INTERP: u32 = 3;

// ---------------------------------------------------------------- ELF crafting

fn elf32(machine: u16, ptypes: &[u32]) -> Vec<u8> {
    let mut b = vec![0u8; 16];
    b[..4].copy_from_slice(&[0x7f, b'E', b'L', b'F']);
    b[4] = 1; // EI_CLASS = ELFCLASS32
    b[5] = 1; // little endian
    b[6] = 1; // EV_CURRENT
    b.extend(2u16.to_le_bytes()); // e_type EXEC
    b.extend(machine.to_le_bytes()); // e_machine at 18
    b.extend(1u32.to_le_bytes()); // e_version
    b.extend(0x0804_8000u32.to_le_bytes()); // e_entry
    b.extend(52u32.to_le_bytes()); // e_phoff
    b.extend(0u32.to_le_bytes()); // e_shoff
    b.extend(0u32.to_le_bytes()); // e_flags
    b.extend(52u16.to_le_bytes()); // e_ehsize
    b.extend(32u16.to_le_bytes()); // e_phentsize
    b.extend((ptypes.len() as u16).to_le_bytes()); // e_phnum
    b.extend(40u16.to_le_bytes()); // e_shentsize
    b.extend(0u16.to_le_bytes()); // e_shnum
    b.extend(0u16.to_le_bytes()); // e_shstrndx
    assert_eq!(b.len(), 52);
    let interp = b"/lib/ld-musl-i386.so.1\0";
    let data_off = 52 + 32 * ptypes.len() as u32;
    for &t in ptypes {
        let (off, sz) = if t == PT_INTERP {
            (data_off, interp.len() as u32)
        } else {
            (0, data_off + interp.len() as u32)
        };
        for v in [t, off, 0x0804_8000 + off, 0x0804_8000 + off, sz, sz, 5, 4] {
            b.extend(v.to_le_bytes());
        }
    }
    b.extend_from_slice(interp);
    b
}

fn elf64(machine: u16) -> Vec<u8> {
    let mut b = vec![0u8; 16];
    b[..4].copy_from_slice(&[0x7f, b'E', b'L', b'F']);
    b[4] = 2; // ELFCLASS64
    b[5] = 1;
    b[6] = 1;
    b.extend(2u16.to_le_bytes());
    b.extend(machine.to_le_bytes());
    b.extend(1u32.to_le_bytes());
    b.extend(0x40_0000u64.to_le_bytes()); // e_entry
    b.extend(64u64.to_le_bytes()); // e_phoff
    b.extend(0u64.to_le_bytes()); // e_shoff
    b.extend(0u32.to_le_bytes()); // e_flags
    b.extend(64u16.to_le_bytes()); // e_ehsize
    b.extend(56u16.to_le_bytes()); // e_phentsize
    b.extend(1u16.to_le_bytes()); // e_phnum
    b.extend(64u16.to_le_bytes()); // e_shentsize
    b.extend(0u16.to_le_bytes());
    b.extend(0u16.to_le_bytes());
    assert_eq!(b.len(), 64);
    b.extend(PT_LOAD.to_le_bytes());
    b.extend(5u32.to_le_bytes());
    for v in [0u64, 0x40_0000, 0x40_0000, 120, 120, 0x1000] {
        b.extend(v.to_le_bytes());
    }
    b
}

// ---------------------------------------------------------------- environment

struct Scratch(PathBuf);
impl Scratch {
    fn new(case: &str) -> Scratch {
        let d = std::env::temp_dir().join(format!("stele-B04-a1-{}-{}", std::process::id(), case));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Scratch(d)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn real_path_dirs() -> Vec<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH").expect("PATH is set")).collect()
}

fn find_in_real_path(name: &str) -> PathBuf {
    for d in real_path_dirs() {
        let p = d.join(name);
        if p.is_file() {
            return p;
        }
    }
    panic!("`{name}` not found in PATH");
}

/// A directory of symlinks to every executable in the real PATH except `file`.
fn shim_without_file(dir: &Path) -> PathBuf {
    let shim = dir.join("nofile-bin");
    fs::create_dir_all(&shim).unwrap();
    for d in real_path_dirs() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let name = e.file_name();
            if name == "file" {
                continue;
            }
            let p = e.path();
            let Ok(md) = fs::metadata(&p) else { continue };
            if !md.is_file() || md.permissions().mode() & 0o111 == 0 {
                continue;
            }
            let link = shim.join(&name);
            if link.symlink_metadata().is_err() {
                let _ = symlink(&p, &link);
            }
        }
    }
    assert!(
        shim.join("file").symlink_metadata().is_err(),
        "shim PATH must not contain `file`"
    );
    for tool in ["bash", "od", "env"] {
        assert!(shim.join(tool).exists(), "shim PATH lacks `{tool}`");
    }
    shim
}

fn script_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("ci/a1-elf-check.sh")
}

#[derive(Clone, Copy)]
enum FileMode {
    /// `file` first on PATH, printing this `file -b` line.
    Stub(&'static str),
    /// `file` absent from PATH.
    Absent,
}

enum Expect {
    Pass,
    Fail(&'static str),
}

fn run_case(case: &str, bytes: &[u8], mode: FileMode, expect: Expect) {
    let bash = find_in_real_path("bash");
    let s = Scratch::new(case);
    let target = s.0.join("subject.bin");
    fs::write(&target, bytes).unwrap();

    let path_var = match mode {
        FileMode::Stub(desc) => {
            let stubdir = s.0.join("stub-bin");
            fs::create_dir_all(&stubdir).unwrap();
            let stub = stubdir.join("file");
            fs::write(&stub, format!("#!/bin/sh\necho '{desc}'\n")).unwrap();
            fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
            let mut dirs = vec![stubdir];
            dirs.extend(real_path_dirs());
            std::env::join_paths(dirs).unwrap()
        }
        FileMode::Absent => {
            let shim = shim_without_file(&s.0);
            std::env::join_paths([shim]).unwrap()
        }
    };

    let out = Command::new(&bash)
        .arg(script_path())
        .arg(&target)
        .env("PATH", path_var)
        .current_dir(&s.0)
        .output()
        .expect("spawn bash");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let ctx = format!(
        "case {case}: exit={:?} stdout={stdout:?} stderr={stderr:?}",
        out.status.code()
    );
    assert!(script_path().is_file(), "ci/a1-elf-check.sh is missing ({ctx})");
    let line = stdout.strip_suffix('\n').unwrap_or(&stdout);
    assert!(!line.contains('\n') && !line.is_empty(), "want exactly one stdout line ({ctx})");
    assert!(line.starts_with("A1: "), "line must start `A1: ` ({ctx})");
    match expect {
        Expect::Pass => {
            assert_eq!(out.status.code(), Some(0), "want exit 0 ({ctx})");
            assert_eq!(line, PASS_LINE, "exact pass line ({ctx})");
        }
        Expect::Fail(phrase) => {
            assert_eq!(out.status.code(), Some(1), "want exit 1 ({ctx})");
            assert!(line.contains(phrase), "line must contain `{phrase}` ({ctx})");
        }
    }
}

// ---------------------------------------------------------------- file wordings

const STATIC_80386: &str =
    "ELF 32-bit LSB executable, Intel 80386, version 1 (SYSV), statically linked, stripped";
const STATIC_I386: &str =
    "ELF 32-bit LSB executable, Intel i386, version 1 (SYSV), statically linked, stripped";
const DYN_I386: &str = "ELF 32-bit LSB pie executable, Intel i386, version 1 (SYSV), dynamically linked, interpreter /lib/ld-musl-i386.so.1, stripped";
const ELF64_DESC: &str =
    "ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, stripped";
const ARM_DESC: &str =
    "ELF 32-bit LSB executable, ARM, EABI5 version 1 (SYSV), statically linked, stripped";
const TEXT_DESC: &str = "ASCII text";

fn static_i386() -> Vec<u8> {
    elf32(3, &[PT_LOAD])
}
fn dynamic_i386() -> Vec<u8> {
    elf32(3, &[PT_INTERP, PT_LOAD])
}
fn dynamic_i386_interp_last() -> Vec<u8> {
    elf32(3, &[PT_LOAD, PT_LOAD, PT_INTERP])
}
fn not_elf() -> Vec<u8> {
    b"#!/bin/sh\necho this is not an ELF file\n".to_vec()
}

// ---------------------------------------------------------------- AC-1 / AC-2 / AC-3

#[test]
fn b04_ac1_static_i386_file_says_intel_80386() {
    run_case("ac1-80386", &static_i386(), FileMode::Stub(STATIC_80386), Expect::Pass);
}

#[test]
fn b04_ac1_static_i386_file_says_intel_i386() {
    run_case("ac1-i386", &static_i386(), FileMode::Stub(STATIC_I386), Expect::Pass);
}

#[test]
fn b04_ac2_static_i386_file_absent() {
    run_case("ac2-pass", &static_i386(), FileMode::Absent, Expect::Pass);
}

#[test]
fn b04_ac3_elf64_with_file() {
    run_case("ac3-64-stub", &elf64(3), FileMode::Stub(ELF64_DESC), Expect::Fail("not 32-bit"));
}
#[test]
fn b04_ac2_ac3_elf64_file_absent() {
    run_case("ac3-64-abs", &elf64(3), FileMode::Absent, Expect::Fail("not 32-bit"));
}
#[test]
fn b04_ac3_elf64_x86_64_with_file() {
    run_case("ac3-64x-stub", &elf64(62), FileMode::Stub(ELF64_DESC), Expect::Fail("not 32-bit"));
}
#[test]
fn b04_ac2_ac3_elf64_x86_64_file_absent() {
    run_case("ac3-64x-abs", &elf64(62), FileMode::Absent, Expect::Fail("not 32-bit"));
}

#[test]
fn b04_ac3_other_machine_with_file() {
    run_case("ac3-arm-stub", &elf32(40, &[PT_LOAD]), FileMode::Stub(ARM_DESC), Expect::Fail("not EM_386"));
}
#[test]
fn b04_ac2_ac3_other_machine_file_absent() {
    run_case("ac3-arm-abs", &elf32(40, &[PT_LOAD]), FileMode::Absent, Expect::Fail("not EM_386"));
}
#[test]
fn b04_ac3_other_machine_claimed_i386_by_file() {
    // `file` must not be trusted over the header bytes.
    run_case("ac3-mips-stub", &elf32(8, &[PT_LOAD]), FileMode::Stub(STATIC_I386), Expect::Fail("not EM_386"));
}

#[test]
fn b04_ac3_dynamic_i386_with_file() {
    run_case("ac3-dyn-stub", &dynamic_i386(), FileMode::Stub(DYN_I386), Expect::Fail("not statically linked"));
}
#[test]
fn b04_ac2_ac3_dynamic_i386_file_absent() {
    run_case("ac3-dyn-abs", &dynamic_i386(), FileMode::Absent, Expect::Fail("not statically linked"));
}
#[test]
fn b04_ac3_dynamic_i386_claimed_static_by_file() {
    run_case("ac3-dyn-lie", &dynamic_i386(), FileMode::Stub(STATIC_80386), Expect::Fail("not statically linked"));
}
#[test]
fn b04_ac2_ac3_dynamic_interp_last_file_absent() {
    run_case("ac3-dyn2-abs", &dynamic_i386_interp_last(), FileMode::Absent, Expect::Fail("not statically linked"));
}

#[test]
fn b04_ac3_not_elf_with_file() {
    run_case("ac3-txt-stub", &not_elf(), FileMode::Stub(TEXT_DESC), Expect::Fail("not an ELF"));
}
#[test]
fn b04_ac2_ac3_not_elf_file_absent() {
    run_case("ac3-txt-abs", &not_elf(), FileMode::Absent, Expect::Fail("not an ELF"));
}
#[test]
fn b04_ac3_not_elf_claimed_elf_by_file() {
    run_case("ac3-txt-lie", &not_elf(), FileMode::Stub(STATIC_80386), Expect::Fail("not an ELF"));
}
#[test]
fn b04_ac2_ac3_short_file_absent() {
    run_case("ac3-short-abs", b"\x7fEL", FileMode::Absent, Expect::Fail("not an ELF"));
}

// ---------------------------------------------------------------- AC-7

#[test]
fn b04_ac7_workflows_run_on_ubuntu_26_04() {
    for f in ["m0-acceptance.yml", "build-substrate.yml"] {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows").join(f);
        let text = fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        let lines: Vec<&str> = text.lines().filter(|l| l.contains("runs-on:")).collect();
        assert!(!lines.is_empty(), "{f}: no runs-on: line");
        for l in lines {
            assert_eq!(l.trim(), "runs-on: ubuntu-26.04", "{f}: B04-AC-7 violated by `{l}`");
        }
    }
}
