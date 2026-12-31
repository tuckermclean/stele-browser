# G06 — paint-goldens

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | D02, S06, L01, L05, R01, R02, R03, R05, F05, B02, H05, G04 | R07 | S |

**Owns:** `tests/png_golden.rs`, `tests/presentational_golden.rs`, `fixtures/presentational.html`, `fixtures/controls.html`, `fixtures/punctuation.html`, `fixtures/inline-spacing.html`, `goldens/basic.png`, `goldens/basic-pre-lodestone.png`, `goldens/presentational.*`, `goldens/controls.*`, `goldens/punctuation.*`, `goldens/inline-spacing.*`, `goldens/chrome-basic.png`, `goldens/attestations.png`

## Purpose

Imported from the code. The goldens of painting and text: the first PNG golden, presentational
attributes, form-control labels, glyph fallback, inline spacing, the browser chrome and the
`about:attestations` page.

- **Through the library** (parse, cascade, box tree, layout, then `backend::raster` at an 800 px viewport
  compared by decoded RGBA pixels, or `backend::tty` at 80 columns compared exactly): `tests/png_golden.rs`
  renders `fixtures/basic.html` (G04) against `goldens/basic.png` and an empty document to a blank white
  canvas; `tests/presentational_golden.rs` renders `fixtures/presentational.html` (`<body text>`, a
  `<center><font size color>` heading, a `bgcolor` paragraph and an `align="right"` paragraph) against
  `presentational.tty.txt` and `presentational.png`, and checks the centring, alignment and colours.
- **Through the binary**, compared by `accept.sh --tty-only` (B02): A3e (`basic.html` → `basic.png`), A3o and
  A3p (`presentational`), A3t and A3u (`controls.html`: a form control's bracket label from its own text,
  its `value`, its `aria-label`, the submit default and the empty `[ ]`; no control there has a `title`,
  although `accept.sh`'s comment says the fixture covers that rung too), A3v and A3w
  (`punctuation.html`: dashes, curly quotes, ellipsis, bullet, `&nbsp;`, `×`, an arrow, an emoji and a CJK
  pair), A3x and A3y (`inline-spacing.html`: flex `gap` forms and inline splits that must not gain or lose
  spaces), A5x (`about:attestations` → `attestations.png`, no fixture file) and, under `--tty-only` only,
  A5u (`--dump-png --chrome` of `fixtures/basic.html` → `chrome-basic.png`).
- `src/main.rs`'s tests (H05) also compare the binary's default `--dump-png` path of `fixtures/basic.html`
  with `goldens/basic.png`, and count at least one missing glyph in `punctuation.html`.
- `presentational.html` is in A3q's contrast corpus (G07).

## Tests

`tests/png_golden.rs` (3 tests), `tests/presentational_golden.rs` (4), and `accept.sh --tty-only`'s A3e,
A3o, A3p, A3t–A3y, A5u and A5x. R03, R05, S06 and F05 cite several of them.

## Changes

R11 keeps the pre-migration PNG bytes as `goldens/basic-pre-lodestone.png` for the
historical raster and default color scheme tests. The CLI comparison uses
`goldens/basic.png` and verifies the live rendering engine at 800 px.

none: imported

## Gate

- **G06-AC-1** — `fixtures/basic.html` renders at 800 px to the pixels of `goldens/basic.png`. *Verify:* `cargo test --locked --jobs 2 --test png_golden -- --exact --test-threads=2 basic_fixture_png_matches_golden_pixels` exits 0.
- **G06-AC-2** — `fixtures/presentational.html` renders at 80 columns exactly as `goldens/presentational.tty.txt`, and at 800 px to the pixels of `goldens/presentational.png`. *Verify:* `cargo test --locked --jobs 2 --test presentational_golden -- --exact --test-threads=2 presentational_fixture_tty_dump_matches_golden presentational_fixture_png_matches_golden_pixels` exits 0.
- **G06-AC-3** — The binary's dumps of `basic.html` (PNG), `presentational.html`, `controls.html`, `punctuation.html` and `inline-spacing.html` (text and PNG each), and of `about:attestations` (PNG), equal their goldens. *Verify:* `CARGO_BUILD_JOBS=2 ./accept.sh --tty-only` prints `PASS A3e`, `PASS A3o`, `PASS A3p`, `PASS A3t`, `PASS A3u`, `PASS A3v`, `PASS A3w`, `PASS A3x`, `PASS A3y` and `PASS A5x`.
- **G06-AC-4** — Every test in the two test files passes. *Verify:* `cargo test --locked --jobs 2 --test png_golden --test presentational_golden -- --test-threads=2` exits 0.
- **G06-AC-5** — The chrome screenshot of `fixtures/basic.html` (`--dump-png --chrome`) is byte-identical to `goldens/chrome-basic.png`. *Verify:* unpinned (A5u passes only at CI's checkout path; it is in `gate.known_red`, SPEC.md D4).

## Risks

- `goldens/chrome-basic.png` holds CI's container path in its address bar, so A5u fails in every other
  checkout (SPEC.md D4).
- `goldens/attestations.png` renders the generated dependency and licence roster (F05): a dependency or
  licence change moves this golden.
- The library tests compare decoded pixels and `accept.sh` compares bytes, so a PNG encoder change can fail
  the `accept.sh` checks while the library tests still pass.
- A golden is blessed only after its render is measured and verified (AGENTS.md non-negotiable 4).
