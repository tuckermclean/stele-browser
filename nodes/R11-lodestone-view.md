# R11 — lodestone-view

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| render | B01, B02, B03, H01, H05, R07, R08 | none | M |

**Owns:** `src/lodestone_host.rs`, `src/lodestone_window.rs`, `src/lodestone_png.rs`, `tests/lodestone.rs`
**Resolves:** #161

## Purpose

Run the same static page through Lodestone in the existing X11 and PNG entry points.
Stele owns the chrome, requests, cookies and history. The engine owns one live
document and its controls. Use the default built-in fonts. Select this integration with
`cargo build --locked --features lodestone` and `STELE_LODESTONE=1` while auditing
compatibility. The default build and the terminal keep Stele's renderer until the
size, dialect and hardware measurements in issue #161 support a change.

## Tests

Add `tests/lodestone.rs`. The red target is
`cargo test --locked --jobs 2 --test lodestone -- --test-threads=2`.
Drive the existing binary on a local styled document. Inspect decoded pixels and
the viewport, and check failure on a missing document. Under the feature, use
loopback HTTP for redirects and asset requests and exercise navigation and form
policy without a public server. Serialize tests sharing the one-document lease.
Exercise window input separately under Xvfb.

## Changes

1. Pin Lodestone and share its Protolith revision with X11 and fbdev. Regenerate the vendor checksums. *R11-AC-1.*
2. Open a Stele response at its effective URL, load styles and images through host policy, and translate links and form data into Stele requests. *R11-AC-2.*
3. Paint a bounded viewport with controls and optional Stele chrome and report preview and settled paint timings. *R11-AC-3.*
4. Keep the document on its own worker. Dispatch chrome input first, route page input and resize to the view, and publish completed frames for the current navigation. *R11-AC-4.*
5. Compare builds, fixture results and costs. *R11-AC-5.*

## Gate

- **R11-AC-1** — One Protolith revision serves Stele and Lodestone. The lock and vendor checksums cover both. *Verify:* `cargo tree --locked --features lodestone -i protolith` and the B07 vendor check in CI.
- **R11-AC-2** — A redirected page uses its final directory for assets. Missing assets leave the page readable. Links and form requests respect host scheme, query and body policy. *Verify:* `cargo test --locked --jobs 2 --features lodestone --test lodestone -- --test-threads=2`.
- **R11-AC-3** — A local styled page renders the expected pixels at the requested viewport size. Diagnostics go to stderr. *Verify:* run the red target with the feature enabled and record the fixture comparison in the PR.
- **R11-AC-4** — The X11 window accepts page input, scroll, zoom, resize, form submission and Back. Navigation drops the prior document before creating its successor and rejects old frames. *Verify:* record the Xvfb run, including a delayed resource followed by another navigation, at the PR head.
- **R11-AC-5** — CI runs the host suite and static i486 build, reports stripped bytes for both configurations and records all acceptance results. *Verify:* link the head's m0-acceptance run and compare its A2 line with the base. List failed gates and missing guest measurements explicitly before any default switch.

## Risks

The starting binary already exceeds 1,474,560 bytes. Linking the native engine
alongside the existing renderer adds a second layout stack. Report the measured
price and keep the charter ceiling in force. Lodestone's static reader handles
trusted fixtures and has no JavaScript runtime. Untrusted content needs isolation.
Before selecting it by default, audit CSS, controls, frames, image formats, text
and fonts against C2, compare first text, settled paint, warm navigation, scroll
and peak memory on identical pages at 16 MiB on a 486, and review any changed
golden pixel by pixel. Preserve the original goldens throughout this experiment.
