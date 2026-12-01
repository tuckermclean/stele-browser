# B04 — a1-elf-check

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| build | B02, B03 | B06 | S |

**Owns:** `tests/accept_a1.rs`
**Resolves:** #117

## Purpose

A1 is meant to prove that `stele-i486` is a statically linked 32-bit i386 ELF. Today it greps the text of
`file -b`: `ELF 32-bit`, `Intel 80386` and `statically linked` (B02). Ubuntu 26.04's `file`, on the
`ubuntu-latest` runners since GitHub moved them, prints `Intel i386` for the same binary, so A1 fails on every
run although A4 runs the binary under `qemu-i386 -cpu 486` in the same job and passes. Its failure line is in
`gate.known_red` (SPEC.md D5), and while it is listed A1 checks nothing: a dynamically linked binary prints the
same line. This node makes A1 check what it means, independently of how one version of `file` words it, and
removes the `known_red` entry.

The owner also chose (the plan's Q7) to pin `runs-on` in both workflows to `ubuntu-26.04` instead of
`ubuntu-latest`, as the repository already pins its builder image by digest, so a runner change arrives as a
reviewed change and not as a red run.

## Tests

- `tests/accept_a1.rs` (new): runs A1's check on files the test writes to a temporary directory (a crafted
  32-bit `EM_386` static ELF, a 64-bit ELF, an ELF for another machine, a dynamically linked one) with a stub
  `file` first on `PATH` printing either wording (`Intel 80386`, `Intel i386`), and checks the verdict and the
  message. A1's check therefore has to be runnable on a given path: a script under `ci/` that `accept.sh`'s A1
  calls, or an `accept.sh` option, the node's choice.
- Red target: `cargo test --locked --jobs 2 --test accept_a1 -- --test-threads=2`.

## Changes

1. A1 reads the ELF header bytes (with `od`): `EI_CLASS` = 1 at offset 4 and `e_machine` = `03 00` at offset
   18. It decides "statically linked" from the binary (no `PT_INTERP` program header) or, where it still asks
   `file`, accepts both wordings. *B04-AC-1, B04-AC-2, B04-AC-3, B04-AC-4.*
2. Each FAIL message says which part failed (not an ELF, not 32-bit, not `EM_386`, not static). *B04-AC-3.*
3. The A1 entry leaves `gate.known_red` in `docs/graph.yaml`, with its comment. *B04-AC-5, B04-AC-6.*
4. Every job of `.github/workflows/m0-acceptance.yml` and `.github/workflows/build-substrate.yml` runs on
   `ubuntu-26.04`. *B04-AC-7.*

## Gate

- **B04-AC-1** — A1 passes for a 32-bit, `EM_386`, statically linked ELF whether `file` says `Intel 80386` or `Intel i386`. *Verify:* `cargo test --locked --jobs 2 --test accept_a1 -- --test-threads=2` exits 0.
- **B04-AC-2** — A1 decides from the header bytes when `file` is absent from `PATH`, with the same verdicts. *Verify:* `cargo test --locked --jobs 2 --test accept_a1 -- --test-threads=2` exits 0.
- **B04-AC-3** — A1 fails for a 64-bit ELF, an ELF whose `e_machine` is not 3, a dynamically linked i386 ELF and a file that is not an ELF, and each FAIL line names the part that failed. *Verify:* `cargo test --locked --jobs 2 --test accept_a1 -- --test-threads=2` exits 0.
- **B04-AC-4** — A1 passes on the real `stele-i486` built by CI. *Verify:* the `accept` job of `m0-acceptance` on the PR's head commit prints `PASS A1`, recorded in the PR.
- **B04-AC-5** — `gate.known_red` no longer lists the A1 line. *Verify:* `! grep -n 'A1: expected' docs/graph.yaml` exits 0.
- **B04-AC-6** — The gate passes with the shorter `known_red`. *Verify:* the `build` and `accept` jobs of `m0-acceptance` on the PR's head commit pass, recorded in the PR.
- **B04-AC-7** — No workflow job runs on `ubuntu-latest`; every `runs-on:` in both workflows is `ubuntu-26.04`. *Verify:* `! grep -n 'runs-on:' .github/workflows/*.yml | grep -v 'runs-on: ubuntu-26.04'` exits 0.

## Risks

- The `od` header read must work on the `accept` job's plain Ubuntu host and in the builder image; both have
  coreutils. A crafted ELF in the test must be minimal but valid enough for the static check's method.
- Pinning `runs-on` means a runner image retired by GitHub turns CI red until a reviewed re-pin.
- `SPEC.md` D5 describes the state before this node; it is retired by the spec PR that follows the node.
- Size: no change to `stele-i486` (no Rust source changes).
