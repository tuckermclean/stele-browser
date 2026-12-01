# B06 — builder-pin

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| build | B02, B03, B04, B05 | B07 | M |

**Owns:** `tools/monolith-builder-audit.Dockerfile`, `tests/builder_pin.rs`
**Resolves:** #120

## Purpose

The monolith-builder image's digest is written twice, in `.github/workflows/build-substrate.yml` and
`.github/workflows/m0-acceptance.yml` (B03), and `ci/ensure-audit-tools.sh` (B02) cites a
`tools/monolith-builder-audit.Dockerfile` that is not there yet. This node lands what `DECISIONS.md` D73
describes: one pin file read by both workflows, the image layer that adds `cargo-auditable` and `cargo-audit` on
top of the pinned image, and the manual workflow that builds and publishes that layer. The owner chose
`DECISIONS.md` D75's Path A (the plan's Q5) and the package `ghcr.io/tuckermclean/stele-builder-audit`, which
this repository owns, rather than a tag inside the upstream builder's package.

## Tests

- `tests/builder_pin.rs` (new): reads `ci/monolith-builder.image` and every file under `.github/workflows/`, and
  `tools/monolith-builder-audit.Dockerfile` with `ci/ensure-audit-tools.sh`.
- Red target: `cargo test --locked --jobs 2 --test builder_pin -- --test-threads=2`.

## Changes

1. `ci/monolith-builder.image`: one digest reference, `ghcr.io/tuckermclean/monolith-builder@sha256:<64 hex>`
   (comment lines allowed), with today's digest. *B06-AC-1.*
2. `build-substrate.yml` and `m0-acceptance.yml`: a `resolve-image` job reads the file, fails unless its
   reference matches `^ghcr\.io/tuckermclean/monolith-builder@sha256:[0-9a-f]{64}$`, and passes it to each
   container job's `container.image`; `build-substrate.yml`'s header comment says so. *B06-AC-2, B06-AC-3.*
3. `tools/monolith-builder-audit.Dockerfile`: `FROM` the pinned digest, one `cargo install --locked --root
   /usr/local` per tool at the exact versions `ci/ensure-audit-tools.sh` pins, no fallback install, the
   registry cache removed, and comments that call the versions pins, not floors. *B06-AC-4.*
4. `.github/workflows/rebuild-monolith-builder.yml` (manual dispatch): runs on `ubuntu-26.04` (B04-AC-7),
   validates its inputs, pins every third-party action by commit SHA, keeps BuildKit provenance on (or records why it is off), pushes to
   `ghcr.io/tuckermclean/stele-builder-audit`, and prints the new digest. *B06-AC-5.*

## Gate

- **B06-AC-1** — `ci/monolith-builder.image` holds exactly one non-comment line, matching `^ghcr\.io/tuckermclean/monolith-builder@sha256:[0-9a-f]{64}$`. *Verify:* `cargo test --locked --jobs 2 --test builder_pin -- --test-threads=2` exits 0.
- **B06-AC-2** — No workflow names a `monolith-builder` image except through the `resolve-image` job's output: no digest or tag of it appears in `.github/workflows/`. *Verify:* `cargo test --locked --jobs 2 --test builder_pin -- --test-threads=2` exits 0.
- **B06-AC-3** — Both workflows run with the resolved image: the `build` and `toolchain` jobs pass on the PR's head commit with the image identity step printing the pinned digest. *Verify:* the `m0-acceptance` and `build-substrate` runs on the PR's head commit, recorded in the PR.
- **B06-AC-4** — The Dockerfile's `FROM` is the pin file's reference, it installs `cargo-auditable` and `cargo-audit` at the same versions as `ci/ensure-audit-tools.sh` with `--locked --root /usr/local`, and it has no fallback install. *Verify:* `cargo test --locked --jobs 2 --test builder_pin -- --test-threads=2` exits 0.
- **B06-AC-5** — `rebuild-monolith-builder.yml` runs only on `workflow_dispatch`, every `runs-on:` in it is `ubuntu-26.04`, every `uses:` of a third-party action is pinned by a 40-hex SHA, and its push target is `ghcr.io/tuckermclean/stele-builder-audit`. *Verify:* `cargo test --locked --jobs 2 --test builder_pin -- --test-threads=2` exits 0.

## Risks

- The first publish is a manual dispatch by the owner, and the package needs this repository's write access;
  CI keeps using the base image and `ci/ensure-audit-tools.sh` (`DECISIONS.md` D74's floor) until a later change pins the
  published audit image.
- A workflow edit needs a credential that may push under `.github/workflows/`.
- B04 pins `runs-on` in the same workflows first; this node keeps that.
- Size: no change to `stele-i486`.
