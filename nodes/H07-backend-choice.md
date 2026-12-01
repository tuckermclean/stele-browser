# H07 — backend-choice

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| shell | H04, H05, R02, R07, R08 | H08 | M |

**Owns:** `src/backend/choice.rs`, `tests/backend_choice.rs`
**Resolves:** #131

## Purpose

The owner, on 2026-11-27 (issue #131): "I don't think the --x11 and --fb need to work as before, I think it
should degrade from x11 to fb to console." Today a plain `stele <url>` (H05) opens the X11 shell when `$DISPLAY`
or `$WAYLAND_DISPLAY` is set and falls back quietly to the terminal shell; `--x11 <url>` forces X11 and exits 1
when it cannot connect; `--tty` forces the terminal shell; the framebuffer is only reached by the one-shot
`--headless --render-fb`. This node makes the interactive choice X11, then the console framebuffer, then the
terminal, with protolith's backends from R07 and R08, and keeps forcing flags as the plan's Q2 set them.

The framebuffer step is interactive in the way the terminal shell is: the page is painted with Stele's pixel
painter onto the framebuffer and redrawn after each key, and keys come from the terminal through the terminal
shell's own parser and browser core (H04's `apply_key`), since protolith's `fbdev` has no input. That reading is
`SPEC.md`'s open decision D6, with its default.

## Tests

- `tests/backend_choice.rs` (new): the choice as a library function in `src/backend/choice.rs` (what was tried,
  why it failed, what was taken, and the stderr lines), fed with probe results; and through the binary
  (`CARGO_BIN_EXE_stele`) with no display and no framebuffer, and with `--x11` or `--fb` forced and unavailable.
- Red target: `cargo test --locked --jobs 2 --test backend_choice -- --test-threads=2`.

## Changes

1. `src/backend/choice.rs` (`pub mod choice` in R02's `src/backend/mod.rs`): the order X11, framebuffer,
   terminal. X11 is taken when `$DISPLAY` is set and the connection succeeds; the framebuffer when one opens
   (`/dev/fb0`, or the device protolith's `fbdev` picks); otherwise the terminal shell. *H07-AC-1, H07-AC-2.*
2. Each step down prints one stderr line naming the backend taken and why the one above failed. *H07-AC-3.*
3. `--x11 <url>`, `--fb <url>` and `--tty <url>` force one backend. A forced backend that cannot open exits
   non-zero with the reason and does not fall back. *H07-AC-4, H07-AC-5.*
4. The framebuffer shell (`SPEC.md` D6). *H07-AC-6.*
5. `stele --help` (or the usage line) says how the backend is chosen, as `README.md` does. *H07-AC-7.*
6. `--headless` modes, `--dump-png --chrome` and every other offline render do not depend on the choice.
   *H07-AC-8.*

## Gate

- **H07-AC-1** — With X11 reachable the choice is X11; with X11 failing and a framebuffer opening it is the framebuffer; with both failing it is the terminal. *Verify:* `cargo test --locked --jobs 2 --test backend_choice -- --test-threads=2` exits 0.
- **H07-AC-2** — `$DISPLAY` unset counts as X11 failing without a connection attempt, and `$WAYLAND_DISPLAY` alone no longer selects X11. *Verify:* `cargo test --locked --jobs 2 --test backend_choice -- --test-threads=2` exits 0.
- **H07-AC-3** — Each step down prints exactly one stderr line naming the backend taken and the reason the one above failed; X11 taken directly prints none. *Verify:* `cargo test --locked --jobs 2 --test backend_choice -- --test-threads=2` exits 0.
- **H07-AC-4** — `stele --x11 <fixture>` with no reachable display exits non-zero with a reason on stderr and does not start another backend. *Verify:* `cargo test --locked --jobs 2 --test backend_choice -- --test-threads=2` exits 0.
- **H07-AC-5** — `stele --fb <fixture>` with no framebuffer exits non-zero with a reason on stderr and does not start another backend. *Verify:* `cargo test --locked --jobs 2 --test backend_choice -- --test-threads=2` exits 0.
- **H07-AC-6** — On the framebuffer, the shell paints the page and applies the terminal shell's keys (scroll, focus, follow, quit) with a repaint after each. *Verify:* `cargo test --locked --jobs 2 --test backend_choice -- --test-threads=2` exits 0, through a fake framebuffer (a temporary sysfs directory and device file, as R08's test uses) and scripted keys on stdin.
- **H07-AC-7** — The help text names the order and the three forcing flags. *Verify:* `cargo test --locked --jobs 2 --test backend_choice -- --test-threads=2` exits 0.
- **H07-AC-8** — Every golden, `--chrome` screenshot included, is unchanged, and the gate passes. *Verify:* the gate passes in CI on the PR's head commit.

## Risks

- **Frozen test lines.** H07-AC-2 contradicts `graphical_display_available_true_when_only_wayland_display_is_set`
  (`src/main.rs:3342-3345`, at main's commit when this plan was written), which asserts that `$WAYLAND_DISPLAY`
  alone counts as a display: it is changed or removed, with the other four `graphical_display_available_*` tests
  (`:3327-3350`) if the function goes. The argument parser's tests may assert `--x11`'s parse. Every line that
  changes is named exactly in the PR for the owner's approval on the node PR (issue #131's rule).
- `SPEC.md` D6 (the framebuffer shell's input) is the owner's to confirm; the PR checks the decision's state first.
- The Linux console needs the terminal in raw mode for keys while the framebuffer shows the page; the
  terminal shell already does that, and the framebuffer shell must restore the console on every exit.
- `README.md`'s text on the choice lands with this plan's spec PR, before the code.
- Size: a small delta (a choice function and a paint loop over existing pieces), measured from CI's A2 line.
