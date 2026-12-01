//! H06 session-cache tests. This file first holds the pins of the imported
//! criteria the node relies on (H01-AC-3, H01-AC-4, H05-AC-19).

use std::process::Command;

const HELLO_GOLDEN: &str = include_str!("../goldens/m0-hello.txt");

fn lib_rs() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs")).expect("read src/lib.rs")
}

fn run_stele(args: &[&str]) -> (String, bool) {
    let out = Command::new(env!("CARGO_BIN_EXE_stele"))
        .args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("run stele");
    (String::from_utf8_lossy(&out.stdout).into_owned(), out.status.success())
}

#[test]
fn h01_ac3_hello_line_is_exactly_the_golden_text() {
    assert_eq!(format!("{}\n", stele::HELLO_LINE), HELLO_GOLDEN, "H01-AC-3");
}

#[test]
fn h01_ac4_dom_util_stays_crate_private() {
    let lib = lib_rs();
    let decls: Vec<&str> = lib.lines().map(str::trim).filter(|l| l.contains("mod dom_util")).collect();
    assert_eq!(decls, vec!["mod dom_util;"], "H01-AC-4: dom_util must be a private `mod dom_util;`");
}

#[test]
fn h01_ac4_library_builds_with_dead_code_allowed() {
    let lib = lib_rs();
    assert!(
        lib.lines().any(|l| l.trim() == "#![allow(dead_code)]"),
        "H01-AC-4: src/lib.rs must keep `#![allow(dead_code)]`"
    );
}

#[test]
fn h05_ac19_no_argument_prints_hello_line() {
    let (stdout, ok) = run_stele(&[]);
    assert!(ok, "H05-AC-19: exit 0");
    assert_eq!(stdout, HELLO_GOLDEN, "H05-AC-19: no argument prints HELLO_LINE");
}

#[test]
fn h05_ac19_unrecognized_mode_prints_hello_line() {
    let (stdout, ok) = run_stele(&["--nonsense"]);
    assert!(ok, "H05-AC-19: exit 0");
    assert_eq!(stdout, HELLO_GOLDEN, "H05-AC-19: unrecognized mode prints HELLO_LINE");
}
