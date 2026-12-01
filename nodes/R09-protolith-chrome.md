# R09 — protolith-chrome

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| render | B01, R02, R05, R07, T04, H05 | R10 | M |

**Owns:** none of its own: it changes only its deps' files.
**Resolves:** #131

## Purpose

The chrome step of the protolith migration (issue #131, the plan's Q2 (d)). `src/backend/chrome.rs` (R05, 824
lines, 26 in-module tests) lays out and draws the `--x11` window's top bar (back, forward, reload, the address
field, attestations, the throbber) and its status bar. `src/backend/address_edit.rs` (R05, 485 lines, 21
in-module tests) is the address field's edit buffer. protolith's `ui` feature has `Button`, `Toggle`,
`TextField`, `TextEdit`, `List` and `Slider` as plain state structs (events in, a response out) drawn on a
protolith canvas with a `Style` or a skin.

The bar's buttons become `Button`s, and the address field a `TextField` whose edit buffer is protolith's
`TextEdit`; `address_edit.rs` is deleted. The layout of the bar and its look stay Stele's: a protolith `Style`,
or a skin, where Stele's look differs from protolith's default bevel. The `--dump-png --chrome` screenshot
(A5u, `goldens/chrome-basic.png`) and every other golden stay byte-identical.

## Tests

- No new test file: `goldens/chrome-basic.png` (A5u, byte-compared in CI) and the chrome's remaining in-module
  tests are the check.
- `src/backend/chrome.rs`'s in-module tests (R05) gain a case, `address_edit_module_is_gone`: the file
  `src/backend/address_edit.rs` (under `CARGO_MANIFEST_DIR`) does not exist. It fails before the change.
- Red target: `cargo test --locked --jobs 2 --lib backend::chrome -- --test-threads=2`.

## Changes

1. The protolith dependency gains the `ui` feature. *R09-AC-1.*
2. `chrome.rs` holds the bar's widgets as protolith `Button`s and a `TextField`, routes the window's events
   through their `handle`, and draws them in Stele's layout and look. *R09-AC-2, R09-AC-3.*
3. `src/backend/address_edit.rs` is deleted; the address field's editing (insert, delete, cursor movement,
   select-all, commit on Enter, cancel on Escape) comes from protolith's `TextEdit`. *R09-AC-4, R09-AC-5.*

## Gate

- **R09-AC-1** — `Cargo.toml`'s protolith entry enables `ui`, still at R07's pinned `rev`. *Verify:* `grep -n '^protolith = ' Cargo.toml` shows `ui` and the same `rev`, recorded in the PR.
- **R09-AC-2** — The `--chrome` screenshot is byte-identical to `goldens/chrome-basic.png`. *Verify:* the `build` job of `m0-acceptance` on the PR's head commit prints `PASS A5u`, recorded in the PR.
- **R09-AC-3** — Clicking back, forward, reload and attestations, and typing a URL and Enter in the address field, navigate as before. *Verify:* `cargo test --locked --jobs 2 --lib backend::chrome -- --test-threads=2` exits 0, and the `x11-smoke` job's log on the PR's head commit is recorded in the PR.
- **R09-AC-4** — `src/backend/address_edit.rs` does not exist and nothing names `address_edit`. *Verify:* `test ! -e src/backend/address_edit.rs && ! grep -rn 'address_edit' src` exits 0.
- **R09-AC-5** — Every other test and golden passes, and the A2 delta is recorded. *Verify:* the `m0-acceptance` run on the PR's head commit, recorded in the PR.

## Risks

- **Frozen test lines.** `address_edit.rs`'s 21 in-module tests go with it, and `chrome.rs`'s tests of its own
  drawing may change with the widgets; `src/main.rs`'s `x11_edit_arg` and `classify_x11_intent_*` tests use
  the address field's focus. As issue #131 sets, every removed or changed test line is named exactly in the PR,
  with the protolith test that covers it, for the owner's approval on the node PR.
- protolith's widgets draw on its XRGB canvas; Stele's chrome draws on the RGBA surface. Copying the widget
  pixels into the surface must give the golden's bytes; a skin or `Style` that cannot reproduce Stele's look
  pixel for pixel is a stop, put to the owner, not a re-bless.
- `TextEdit` keeps to one line, which is all the address field needs.
- Size: protolith's `ui` replaces Stele's edit buffer and part of the chrome's drawing; measured from CI's A2
  line.
