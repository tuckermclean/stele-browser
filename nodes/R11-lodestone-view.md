# R11 — lodestone-view

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| render | B01, B02, B03, H01, H03, H04, H05, G07, L05, R02, R07, R08 | F06 | M |

**Owns:** `src/lodestone_host.rs`, `src/lodestone_window.rs`, `src/lodestone_png.rs`, `src/lodestone_tty.rs`, `engine/`, `tests/lodestone.rs`, `tools/486-lab/`
**Resolves:** #161

## Purpose

Use Lodestone for document rendering in every mode. Stele owns transport, chrome,
cookies, forms, frames, history and output devices. No selector is required.
Distribute one static executable in a gzip stream, unpacked once before launch.

## Tests

Run sh engine/prepare.sh before Cargo. Exercise the default executable on a styled
local page, loopback requests, navigation and forms. Verify progressive image paints,
X11 input under Xvfb, the existing render goldens and the shipped executable under QEMU.

## Changes

1. Share a pinned Protolith and apply Stele's adapter to the locked Lodestone source. *R11-AC-1.*
2. Use Stele resource policy and preserve styles through image updates and resize. *R11-AC-2.*
3. Render PNG, tty, framebuffer and X11 through Lodestone. *R11-AC-3.*
4. Dispatch chrome input first and preserve navigation and form controls. *R11-AC-4.*
5. Disable unwind tables on the aborting i486 target and ship deterministic gzip. *R11-AC-5.*

## Gate

- **R11-AC-1** — One Protolith revision serves Stele and Lodestone. The lock and vendor checksums cover both. *Verify:* `cargo tree --locked -i protolith` and the B07 vendor check in CI.
- **R11-AC-2** — A redirected page uses its final directory for assets. Missing assets leave the page readable. Links and form requests respect host scheme, query and body policy. *Verify:* `cargo test --locked --jobs 2 --test lodestone -- --test-threads=2`.
- **R11-AC-3** — A local styled page renders the expected pixels at the requested viewport size. Diagnostics go to stderr. *Verify:* run the red target on the default build and record the fixture comparison in the PR.
- **R11-AC-4** — The X11 window accepts page input, scroll, zoom, resize, form submission and Back. Navigation drops the prior document before creating its successor and rejects old frames. *Verify:* record the Xvfb run, including a delayed resource followed by another navigation, at the PR head.
- **R11-AC-5** — CI runs the host suite and checks the one audited static ELF under QEMU. Its gzip distribution must fit 1,474,560 bytes. *Verify:* link the head acceptance run, record both A2 sizes and compare with the base. Report remaining failures and guest measurements.

## Risks

Review touched features and the C2 dialect, including controls, frames and fonts. Verify
changed renders before blessing. Compare first paint, scroll, warm navigation and memory
at 16 MiB on a 486. Omitting unwind tables limits stack traces. Gzip runs once at install.
