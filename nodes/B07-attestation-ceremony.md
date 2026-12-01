# B07 — attestation-ceremony

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| build | B01, B02, B03, B05, B06, R07 | none | L |

**Owns:** `tests/attestation_checks.rs`
**Resolves:** #118

## Purpose

Charter C8 asks for "vendored crates + lockfile + cargo-auditable — the dependency manifest embedded IN the
binary", and the build brief's A6 for "`cargo audit`-clean vendored deps; binary built with cargo-auditable".
On main only the covenant grep (A6) and the TLS-symbol check (A6a) are live; `ci/ensure-audit-tools.sh` (B02,
`DECISIONS.md` D74) can install `cargo-auditable` and `cargo-audit`, but nothing uses them. This node lands the ceremony, after
the protolith dependency (R07), so protolith enters C8 once (the plan's Q1).

The owner's decisions (the plan's Q3 and Q4), recorded as `DECISIONS.md` D77:
- Crates are vendored at build time and only the checksums are committed: no `vendor/` directory in the
  repository. The `-Zbuild-std` std crates (rust-src's own lockfile) are vendored with them; they count as
  accounted for, pinned by C9's toolchain.
- A git package passes the vendor check only when its lock source pins a full 40-hex commit and its vendored
  copy matches that commit. Every other package without a checksum, apart from the root crate `stele`, fails.

What "the committed checksums" are is `SPEC.md` D7, decided by the owner (PR 140, 2026-12-01): a committed
`ci/vendor-checksums.txt` for what `Cargo.lock` does not checksum; committing nothing new was rejected.

## Tests

- `tests/attestation_checks.rs` (new): runs each check on inputs the test builds in a temporary directory: a
  lock and a vendor tree, an ELF with and without a `.dep-v0` section, an advisory database and a lock.
- Red target: `cargo test --locked --jobs 2 --test attestation_checks -- --test-threads=2`.

## Changes

1. **Vendoring at build time.** A script under `ci/` runs `cargo vendor --locked` (with rust-src's library
   crates as a second source) into `vendor/`, which `.gitignore` lists; the build reads it through a `[source]`
   replacement applied at build time, so a checkout without `vendor/` builds as today. The i486 release build and
   the host build work offline (`--offline --locked`) from it. *B07-AC-1, B07-AC-6.*
2. **Committed checksums** (`SPEC.md` D7): `ci/vendor-checksums.txt` lists every vendored package not
   checksummed by `Cargo.lock` (the std crates; protolith) with its name, version, source and the checksum of its
   vendored copy; registry crates are checked against `Cargo.lock`'s `checksum`. *B07-AC-1, B07-AC-2.*
3. **The vendor check**, in `accept.sh`: every locked package has a vendored directory whose
   `.cargo-checksum.json` `package` hash equals its checksum; no vendored crate is missing from the lock; a git
   package passes only with a full-SHA source and a vendored copy matching the committed checksum for that
   commit; any other package without a checksum except `stele` fails. *B07-AC-1, B07-AC-2.*
4. **A cargo-auditable binary.** The i486 release build in `m0-acceptance.yml` uses `cargo auditable build`
   with the tool from `ci/ensure-audit-tools.sh`; the size of the `.dep-v0` section is reported against the
   floppy. *B07-AC-3, B07-AC-6.*
5. **The provenance check**, in `accept.sh`: the binary has a non-empty `.dep-v0` section, read without
   writing the binary (`readelf -S`, or `objcopy` to `/dev/null`, with the section's absence an error), and its
   decompressed JSON lists the same packages and versions as the i486-filtered lock graph (the filter
   `tools/gen-attestations.py` uses). *B07-AC-3.*
6. **The audit check**, in `accept.sh`: `cargo audit` against `Cargo.lock` with a pinned advisory-db revision,
   or with the revision used printed; a fetch failure is PENDING (`DECISIONS.md` D74); a vulnerability advisory is FAIL. *B07-AC-4.*
7. Each check prints PASS, FAIL or PENDING (tooling or network absent), under its own A6 label, with a message
   naming the part that failed; PENDING is judged from the artifacts and the tools' exit codes, not from which
   tools are on `PATH`. *B07-AC-5.*

## Gate

- **B07-AC-1** — The vendor check passes on a vendor tree that matches the lock and the committed checksums, and fails when a crate's checksum differs, when a locked crate is missing, when the vendor tree holds an extra crate, and when a path dependency other than `stele` is added to the lock. *Verify:* `cargo test --locked --jobs 2 --test attestation_checks -- --test-threads=2` exits 0.
- **B07-AC-2** — A git package passes when its source pins a 40-hex commit and its vendored copy matches the committed checksum; it fails with a branch, tag or short revision, and when its vendored copy differs. *Verify:* `cargo test --locked --jobs 2 --test attestation_checks -- --test-threads=2` exits 0.
- **B07-AC-3** — The provenance check fails on an ELF with no `.dep-v0` section and on a section whose package list differs from the lock, passes on a matching one, and leaves the binary's bytes and mtime unchanged. *Verify:* `cargo test --locked --jobs 2 --test attestation_checks -- --test-threads=2` exits 0.
- **B07-AC-4** — The audit check is PENDING when the advisory database cannot be fetched, FAILs on a lock with a known vulnerability (a fixture lock and a fixture database), and passes on a clean one, printing the database revision it used. *Verify:* `cargo test --locked --jobs 2 --test attestation_checks -- --test-threads=2` exits 0.
- **B07-AC-5** — Each of the three checks prints exactly one PASS, FAIL or PENDING line under its own A6 label, and a FAIL names the part that failed. *Verify:* `cargo test --locked --jobs 2 --test attestation_checks -- --test-threads=2` exits 0.
- **B07-AC-6** — In CI the i486 build is offline from the build-time `vendor/` and `cargo auditable build`, and the vendor, provenance and audit checks pass (audit PENDING only on a recorded fetch failure); the A2 line and the `.dep-v0` size are recorded. *Verify:* the `m0-acceptance` run on the PR's head commit, its A6 lines and A2 line recorded in the PR.
- **B07-AC-7** — No `vendor/` directory is tracked, and `.gitignore` ignores `vendor/`. *Verify:* `test -z "$(git ls-files vendor)" && git check-ignore -q vendor/x` exits 0.

## Risks

- **Superseded criterion.** B01-AC-12 says `.gitignore` does not ignore `vendor/` (unpinned). B07-AC-7 states the
  new behaviour; the node PR sets B01-AC-12's *Verify* to `superseded by B07-AC-7`.
- `objcopy --dump-section` exits 0 when the section is missing (GNU objcopy 2.44 only warns), and writing to the
  input rewrites it: the provenance check must not rely on either.
- An "unsound" informational advisory (rustix 1.1.4 has RUSTSEC-2026-0486) is a warning in `cargo audit`'s
  default output, not a FAIL; a vulnerability is.
- Vendoring at build time needs the network for the build job, as today's `cargo` fetch does; the offline
  property holds from the vendored tree onward.
- `cargo vendor` also vendors the Windows-only crates in the lock (`windows-sys`, `windows-link`); with
  build-time vendoring they cost no repository space, and the vendor check expects every locked package.
- Size: the `.dep-v0` section adds a compressed manifest to `stele-i486`, measured from CI's A2 line against the
  floppy.
