# H01 — crate-root

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | D01, D03, F01, S07, S08, T03, I01, I02, I03, L01, R01, R02, H02, H03, H04 | H05, H06, H08, R11 | S |

**Owns:** `src/lib.rs`

## Purpose

Imported from the code. `src/lib.rs` is the root of the `stele` library crate. It declares the module
tree, and with it what the binary (H05) and the integration tests in `tests/` can reach.

- Public modules: `backend`, `bg_images`, `browser`, `dom`, `fetch`, `form`, `frames`, `img`, `images`,
  `layout`, `style`, `stylesheets`, `surface` and `text`. `dom_util` is the one crate-private module.
- `#![allow(dead_code)]` covers the whole library; its comment dates from the interface freeze, when
  bodies were stubs.
- `HELLO_LINE` is the line the binary prints with no arguments, `stele 0.1.0 — M0 toolchain hello: i486
  binary live`, which is acceptance A4's golden `goldens/m0-hello.txt`.

A node that adds a module to the library changes this file, so it depends on H01.

## Tests

No test of its own. Every integration test in `tests/` and the binary's own tests compile against the
public modules declared here. A4 in `accept.sh` compares the i486 binary's no-argument output with
`goldens/m0-hello.txt` in CI's `accept` job.

## Changes

none: imported

## Gate

- **H01-AC-1** — `form` and `frames` are public modules of the library, reachable from `tests/`. *Verify:* `cargo test --locked --jobs 2 --test form_submit --test frames_golden -- --test-threads=2` exits 0.
- **H01-AC-2** — `browser` is a public module, reachable from the binary. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::parse_args_defaults_when_empty` exits 0.
- **H01-AC-3** — `HELLO_LINE` is exactly the text of `goldens/m0-hello.txt`. *Verify:* `cargo test --locked --jobs 2 --test session_cache -- --exact --test-threads=2 h01_ac3_hello_line_is_exactly_the_golden_text` exits 0 (pinned by H06).
- **H01-AC-4** — `dom_util` stays crate-private, and the library builds with `dead_code` allowed. *Verify:* `cargo test --locked --jobs 2 --test session_cache -- --exact --test-threads=2 h01_ac4_dom_util_stays_crate_private h01_ac4_library_builds_with_dead_code_allowed` exits 0 (pinned by H06).

## Risks

- The crate doc comment still describes the Wave 1 interface freeze ("Bodies are stubbed") and lists the
  modules of that time; it is out of date, and `#![allow(dead_code)]` hides unused code across the whole
  library.
- `HELLO_LINE` names version 0.1.0 by hand; it does not follow `Cargo.toml`'s version.
