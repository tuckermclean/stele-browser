# R07 — protolith-x11

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| render | B01, R06, H05, H06, F05, G06 | B07, H07, H08, R08, R09, R10, R11, T04 | L |

**Owns:** none of its own: it changes only its deps' files.
**Resolves:** #131

## Purpose

The owner decided on 2026-11-27 (issue #131, which settles `SPEC.md` D1) that Stele moves to protolith, the
pixel, window and input library that started as Stele's own backend code: `std` only, no dependencies,
`#![forbid(unsafe_code)]`, features `x11`, `fbdev`, `canvas`, `bmp`, `font`, `font-terminus-*` and `ui`. Stele
stops keeping its own copy of anything protolith does. This is the first of the migration's nodes (the plan's
Q2 split: R07 X11, R08 framebuffer, H07 the backend choice, T04 the font, R09 the chrome, R10 the page's form
controls). It adds the dependency and moves the `--x11` window onto `protolith::x11`.

`src/backend/x11.rs` (R06, 2,051 lines, 68 in-module tests) is Stele's hand-written X11 client: `DISPLAY` and
Xauthority parsing, the setup handshake, the request encoders with `PutImage` banding, keyboard mapping and
keysyms, event parsing, the socket shim (`XConnection`), and Stele's own logic on top: intent coalescing
(`XIntent`, `EditIntent`, `coalesce`) and `hit_test_pixel`, the page-side hit test of links and image maps.
After this node the file holds only that Stele logic, as the adapter between `protolith::x11`'s events and the
browser loop; everything protolith does is deleted from it. `backend::x11::hit_test_pixel` stays where it is,
so L01's account of who hit-tests image maps stays true.

## Tests

- No new test file: the existing tests and goldens are the check, and they pass unchanged except the in-module
  tests of deleted code and the roster count (Risks), each deleted test listed in the PR with the protolith test
  that covers the same behaviour, and the case below.
- `src/fetch/attestations_tests.rs` (F05) gains a case, `protolith_is_credited_with_its_licence`:
  `find("protolith").spdx` is `(MIT OR Apache-2.0) AND OFL-1.1`. It fails before the change (`find` panics on a
  missing entry). `goldens/attestations.png` changes, because the i486 crate roster gains protolith; the tester
  re-blesses it after the implementer's change under `SPEC.md` D2, measured and pixel-verified.
- Red target: `cargo test --locked --jobs 2 --lib fetch::attestations -- --test-threads=2`.

## Changes

1. `Cargo.toml`: `protolith` as a git dependency pinned by `rev` to one full 40-hex commit, with
   `default-features = false` and only the features this node uses (`x11`); `Cargo.lock` follows with
   `--locked` builds. *R07-AC-1, R07-AC-2.*
2. `run_x11` (H05) opens its window, presents its frames and reads its events and keys through
   `protolith::x11`. *R07-AC-3, R07-AC-6.*
3. `src/backend/x11.rs` keeps Stele's intents, `coalesce` and `hit_test_pixel`, and loses the protocol
   client, the encoders, the setup and Xauthority parsing, the keyboard mapping, the event parser and the
   socket shim. *R07-AC-4.*
4. `tools/gen-attestations.py` regenerates `src/fetch/attestations_data.rs`, which then lists protolith with
   its licence (`(MIT OR Apache-2.0) AND OFL-1.1`); the `about:attestations` golden is re-blessed. *R07-AC-5.*

## Gate

- **R07-AC-1** — `Cargo.toml` names `protolith` with `git` and a `rev` of exactly 40 hex characters, and `Cargo.lock`'s source for it ends in `#<that same sha>`. *Verify:* `grep -nE '^protolith = .*rev = "[0-9a-f]{40}"' Cargo.toml` and `grep -n 'source = "git+https://github.com/tuckermclean/protolith' Cargo.lock` both print a line and the two SHAs match, recorded in the PR.
- **R07-AC-2** — The i486 release build still succeeds with `--locked`, the binary stays static with `panic=abort`, and the A2 line reports its size and delta. *Verify:* the `m0-acceptance` run on the PR's head commit passes its i486 build and `accept` job, with the A2 line and the delta from main's recorded in the PR.
- **R07-AC-3** — `stele --x11 file://…/fixtures/basic.html` opens a window under Xvfb and is still running after the smoke's wheel storm. *Verify:* the `x11-smoke` job of `m0-acceptance` on the PR's head commit prints `x11-smoke: stele --x11 was still running after the wheel storm (no crash) -- OK`, its log recorded in the PR (the job is non-gating, so the PR records the line either way).
- **R07-AC-4** — `src/backend/x11.rs` no longer defines the protocol client: no `XConnection`, `parse_display`, `parse_xauthority`, `parse_setup_reply`, `encode_*`, `put_image_requests`, `parse_keyboard_mapping_reply` or `parse_event`; `hit_test_pixel` is still `stele::backend::x11::hit_test_pixel`. *Verify:* `! grep -nE 'struct XConnection|fn (parse_display|parse_xauthority|parse_setup_reply|encode_[a-z_]+|put_image_requests|parse_keyboard_mapping_reply|parse_event)\b' src/backend/x11.rs` exits 0 and `cargo test --locked --jobs 2 --lib backend::x11 -- --test-threads=2` exits 0.
- **R07-AC-5** — `about:attestations` lists protolith with its licence, and A5x passes on the re-blessed golden. *Verify:* `cargo test --locked --jobs 2 --lib fetch::attestations -- --test-threads=2` exits 0 and `CARGO_BUILD_JOBS=2 ./accept.sh --tty-only` exits 0 apart from `gate.known_red`.
- **R07-AC-6** — Every other test and golden passes unchanged. *Verify:* the gate passes in CI on the PR's head commit.

## Risks

- **Frozen test lines.** Deleting the client deletes `src/backend/x11.rs:1178-1876` (at main's commit when this
  plan was written): the 52 in-module tests from `parse_display_plain_local` to `parse_event_short_buffer_is_none`
  and their helpers `xauth_entry`, `synth_setup_reply` and `synth_event`. The six `coalesce_*` and ten
  `hit_test_pixel_*` tests stay unchanged. `src/fetch/attestations_tests.rs:101` changes `DEPS.len()`'s expected
  count from 24 to 25. `src/main.rs`'s in-module tests `classify_x11_intent_ctrl_q_quits_focused_or_unfocused`,
  `classify_x11_intent_focused_routes_to_edit_and_q_no_longer_quits`,
  `classify_x11_intent_shift_column_reaches_through_to_edit_insert`,
  `classify_x11_intent_unfocused_matches_pre_packet_behavior_exactly`,
  `classify_x11_intent_wheel_scroll_is_gated_on_address_focus` and their helper `key_press` build raw X11
  keycode events, and change if `classify_x11_intent` takes protolith's events. As issue #131 sets, every
  removed or changed test line is named exactly in the PR and needs the owner's own approval on the node PR;
  R06's criteria that cite removed tests become history.
- **Pixel format.** protolith presents `0x00RRGGBB` words or RGBA bytes; Stele's surface is RGBA
  (`src/surface/` stays, the plan's Q2). The conversion must give the same window pixels.
- **The pin.** A git dependency has no checksum in `Cargo.lock`; B07's vendor check accepts it only because the
  `rev` pins a full commit (the owner's answer to the plan's Q3). Moving the pin is a separate change.
- **Covenant.** protolith has no dependencies and no `unsafe`, so C1, C4 and C8's roster grow by one crate; its
  `rust-version` (1.75) is below the pinned nightly (C9).
- **Size.** protolith's X11 client replaces Stele's own of about the same scope; the expected delta is small
  either way, measured from CI's A2 line (main's headroom under the floppy is under 50 KB).
- The Xvfb smoke is non-gating; a flaky run is recorded, not hidden.
