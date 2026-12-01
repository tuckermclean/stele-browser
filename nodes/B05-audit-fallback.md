# B05 — audit-fallback

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| build | B02 | B06, B07 | S |

**Owns:** `tests/audit_tools_bootstrap.rs`
**Resolves:** #122

## Purpose

`ci/ensure-audit-tools.sh` (B02, `DECISIONS.md` D74) installs `cargo-auditable` and `cargo-audit` at pinned versions
when they are missing. When the default `cargo-audit` install fails, it retries with
`--no-default-features --features fix,vendored-openssl`. cargo-audit 0.22.2 has no `vendored-openssl` feature
(the crates.io index lists `binary-scanning`, `default` and `fix`), so the retry always fails with "does not
contain this feature" (rc=101). This node removes that dead fallback, or replaces it with one that works with
the pinned version's features, tested.

## Tests

- `tests/audit_tools_bootstrap.rs` (new): runs `ci/ensure-audit-tools.sh` with a stub `cargo` first on `PATH`
  that records its arguments and fails the default install (and, in a second case, succeeds), and checks the
  recorded calls and the exit code.
- Red target: `cargo test --locked --jobs 2 --test audit_tools_bootstrap -- --test-threads=2`.

## Changes

1. The fallback asks only for features that cargo-audit at the script's pinned version has, or is removed.
   *B05-AC-1, B05-AC-2.*
2. The script's exit codes (0 tools present or installed, 3 absent and uninstallable, which `accept.sh` reports
   as PENDING) and its no-op when the tools are on `PATH` stay as they are. *B05-AC-2, B05-AC-3.*

## Gate

- **B05-AC-1** — With a stub `cargo` whose default `cargo-audit` install fails, no recorded `cargo install` call asks for `vendored-openssl` or any feature outside `binary-scanning`, `default` and `fix`. *Verify:* `cargo test --locked --jobs 2 --test audit_tools_bootstrap -- --test-threads=2` exits 0.
- **B05-AC-2** — When the default install fails and no working fallback exists, the script exits 3 with a message naming the tool; when a kept fallback succeeds, it exits 0. *Verify:* `cargo test --locked --jobs 2 --test audit_tools_bootstrap -- --test-threads=2` exits 0.
- **B05-AC-3** — With both tools already on `PATH` the script calls no `cargo install` and exits 0. *Verify:* `cargo test --locked --jobs 2 --test audit_tools_bootstrap -- --test-threads=2` exits 0.

## Risks

- The stub `cargo` must stand first on `PATH` so the test never reaches crates.io.
- B06's image layer uses the same two version pins; it installs without a fallback.
- Size: no change to `stele-i486`.
