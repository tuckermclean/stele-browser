# R10 — protolith-form-controls

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| render | D01, H02, H05, L01, R02, R03, R05, R07, R09 | B09, H08 | L |

**Owns:** `src/backend/page_controls.rs`, `tests/form_controls.rs`
**Resolves:** #131

## Purpose

The form-control step of the protolith migration (issue #131, the plan's Q2 (e)). Layout produces `Interactive`
carriers for a page's `<input>`, `<button>`, `<textarea>` and `<select>` (L01, L05), and the raster painter
(R03) draws them from the document's state. The terminal shell (H04) lets a user focus, edit, toggle and submit
them; the `--x11` window today follows only links and image maps (`hit_test_pixel`), so its forms cannot be
used.

In the `--x11` window, each control's interaction state and input handling come from protolith's widgets:
`TextField` with `TextEdit` for single-line text inputs, `Toggle` for checkboxes and radio buttons, `Button` for
buttons and submit, `List` for `<select>`. `src/backend/raster.rs` still paints them, because CSS decides how a
control looks; the widget's state is what it paints. `src/form.rs` (H02), the HTML 4.01 submission rules, stays
Stele's. Two pieces protolith lacks wait for protolith issues and are not built here: a multi-line `<textarea>`
editor (`TextEdit` keeps to one line) and a drop-down for a single-row `<select>`. The terminal shell keeps H04's
own form handling, since protolith has no terminal backend.

## Tests

- `tests/form_controls.rs` (new): lays out `fixtures/forms.html` (G04) or a page the test writes, builds the page
  controls of `src/backend/page_controls.rs` from its fragments, feeds protolith events (clicks at a control's
  rectangle, keys), and checks each control's state, the painted pixels inside its rectangle, and the request
  a submit produces through `form::serialize_submit_with_overrides`.
- Red target: `cargo test --locked --jobs 2 --test form_controls -- --test-threads=2`.

## Changes

1. `src/backend/page_controls.rs` (`pub mod page_controls` in R02's `src/backend/mod.rs`): one protolith widget
   per enabled control carrier, keyed by its node, with focus order in document order. *R10-AC-1, R10-AC-5.*
2. Text inputs: a click focuses the field, typed keys edit it through `TextEdit`, and the painted field shows
   the value and the cursor. *R10-AC-1.*
3. Checkboxes toggle and radio buttons select one per `name` group in their form. *R10-AC-2.*
4. A submit button or Enter in a text field submits its form with the widgets' values. *R10-AC-3.*
5. `<select size>1>` and `<select multiple>` take their selection from a `List`; a single-row `<select>` changes
   its selection with the arrow keys and shows it, with no drop-down. *R10-AC-4.*
6. `run_x11` (H05) routes clicks and keys on the page to the controls, with Tab and Shift-Tab moving focus
   through the address field and the page's controls. *R10-AC-5, R10-AC-6.*

## Gate

- **R10-AC-1** — Clicking a text input and typing `abc`, Backspace and `d` leaves its value `abd`, and the painted pixels inside its rectangle change accordingly. *Verify:* `cargo test --locked --jobs 2 --test form_controls -- --test-threads=2` exits 0.
- **R10-AC-2** — A click toggles a checkbox; a click on a radio button selects it and clears the others of its group in the same form; disabled controls ignore input. *Verify:* `cargo test --locked --jobs 2 --test form_controls -- --test-threads=2` exits 0.
- **R10-AC-3** — Submitting a GET form gives the action URL with the encoded values as its query; a POST form gives a body with `application/x-www-form-urlencoded`; both equal what `form::serialize_submit_with_overrides` returns for the same values. *Verify:* `cargo test --locked --jobs 2 --test form_controls -- --test-threads=2` exits 0.
- **R10-AC-4** — A list-box `<select>` and a single-row `<select>` change their selection with the arrow keys (and clicks, for the list box), and the submitted value follows. *Verify:* `cargo test --locked --jobs 2 --test form_controls -- --test-threads=2` exits 0.
- **R10-AC-5** — Tab and Shift-Tab move focus through the address field and the enabled controls in document order. *Verify:* `cargo test --locked --jobs 2 --test form_controls -- --test-threads=2` exits 0.
- **R10-AC-6** — Every golden is unchanged (headless renders show the document's initial state), and the gate passes. *Verify:* the gate passes in CI on the PR's head commit, with `git diff --stat origin/main -- goldens` empty.

## Risks

- A typed value can be wider than the field; the painter clips it to the control's rectangle and the layout does
  not move (no re-layout on a key, charter C2(d)).
- `<textarea>` stays read-only in the window, and a single-row `<select>` has no drop-down, until protolith has
  the widgets; the protolith issues for them are opened outside this node, and a later node pins the protolith
  commit that has them.
- **Frozen test lines.** None expected; any in-module test line that must change is named exactly in the PR for
  the owner's approval on the node PR (issue #131's rule).
- Size: new interaction code in the window shell over existing widgets; measured from CI's A2 line, with the
  floppy headroom in mind.
