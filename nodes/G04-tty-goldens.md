# G04 — tty-goldens

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | D01, D02, S05, S06, S07, S08, L01, L05, R02, H03, F01, B02, H05 | G01, G03, G06, G07 | M |

**Owns:** `tests/tty_golden.rs`, `tests/tty_color_golden.rs`, `tests/author_css_golden.rs`, `tests/block_in_inline_golden.rs`, `tests/details_golden.rs`, `tests/entities_golden.rs`, `tests/lists_golden.rs`, `tests/media_query_golden.rs`, `tests/noscript_golden.rs`, `tests/frames_golden.rs`, `fixtures/basic.html`, `fixtures/forms.html`, `fixtures/tables.html`, `fixtures/text-align.html`, `fixtures/tty-color.html`, `fixtures/author-css.html`, `fixtures/block-in-inline.html`, `fixtures/details.html`, `fixtures/entities.html`, `fixtures/lists.html`, `fixtures/media-query.html`, `fixtures/noscript.html`, `fixtures/frames.html`, `fixtures/frame_*`, `fixtures/link-css.*`, `fixtures/color-scheme.html`, `goldens/basic.tty.txt`, `goldens/forms.tty.txt`, `goldens/tables.tty.txt`, `goldens/text-align.txt`, `goldens/tty-color.ansi`, `goldens/author-css.tty.txt`, `goldens/block-in-inline.txt`, `goldens/block-in-inline.pre-lodestone.txt`, `goldens/details.tty.txt`, `goldens/entities.tty.txt`, `goldens/lists.tty.txt`, `goldens/media-query-*`, `goldens/noscript.tty.txt`, `goldens/frames.tty.txt`, `goldens/link-css.tty.txt`, `goldens/m0-hello.txt`

## Purpose

Imported from the code. The text goldens: fixtures rendered to the tty text grid and compared exactly
with a checked-in dump, the tests that compare them, and the fixtures the `src/main.rs` tests read for
`<link>` style sheets and `--color-scheme`.

- **Through the library** (parse, cascade, box tree, layout, `backend::tty`; 80 columns unless noted;
  the fixture is read with `include_str!` and the golden compared after its trailing newlines are
  trimmed): `tests/tty_golden.rs` (`basic.html`, `tables.html`, `forms.html` and `text-align.html` against
  `basic.tty.txt`, `tables.tty.txt`, `forms.tty.txt` and `text-align.txt`; an empty document and a
  `display: none` root dump to empty text), `tests/tty_color_golden.rs` (`tty-color.html` at 40 columns
  against the ANSI dump `tty-color.ansi`), `tests/author_css_golden.rs` (`author-css.html` with its
  author sheet), `tests/block_in_inline_golden.rs`, `tests/details_golden.rs`, `tests/entities_golden.rs`,
  `tests/lists_golden.rs`, `tests/noscript_golden.rs`, and `tests/media_query_golden.rs` (`media-query.html`
  at 80 and 40 columns, against `media-query-wide.tty.txt` and `media-query-narrow.tty.txt`).
  Each file but `tty_color_golden.rs` also has tests of what the render must show (a collapsed `<details>` body absent, entities
  decoded, list markers, `<noscript>` content shown, the sidebar per width, and so on).
- **`tests/frames_golden.rs`** reads `fixtures/frames.html` from disk and renders it with `frames::render`,
  which fetches its frames `frame_nav.html` and `frame_main.html` through `file://`, against
  `goldens/frames.tty.txt`; `basic.html` is
  not a frameset; `frame_cycle_a.html` and `frame_cycle_b.html` frame each other and must finish in 5 s.
- **Read by `src/main.rs`'s tests** (H05): `fixtures/link-css.html` with `fixtures/link-css.css` (an external
  sheet over a real `file://` fetch) against `goldens/link-css.tty.txt`, and `fixtures/color-scheme.html`
  (paragraphs shown by `[data-theme="dark"]` and by `@media (prefers-color-scheme: dark)`). `src/frames.rs`'s
  tests also read the `link-css` pair.
- **Through the binary**, by `accept.sh --tty-only` (B02): A3 (`basic`), A3b (`tables`), A3c (`forms`), A3d
  (`frames`), A3h and A3i (`media-query` at 80 and 40 columns), A3j (`details`), A3k (`noscript`), A3l
  (`entities`), A3m (`lists`) and A3n (`block-in-inline`) compare `--headless --dump-text` with the same
  goldens. `goldens/m0-hello.txt` is what the i486 binary prints with no arguments (A4, CI's `accept` job).
- `fixtures/basic.html` is also read by G01, G03, G06 and G07's tests and by the A3e, A5u and A3q checks.

## Tests

The ten test files above (6, 1, 4, 3, 3, 7, 5, 6, 2 and 3 tests), the `src/main.rs` tests named in the
Gate, and `accept.sh --tty-only`'s A3–A3d and A3h–A3n. R02, S05–S08, D02, L05 and H03 cite many of them.

## Changes

none: imported

## Gate

- **G04-AC-1** — `fixtures/basic.html`, `tables.html`, `forms.html` and `text-align.html` render at 80 columns exactly as `goldens/basic.tty.txt`, `tables.tty.txt`, `forms.tty.txt` and `text-align.txt`. *Verify:* `cargo test --locked --jobs 2 --test tty_golden -- --exact --test-threads=2 basic_fixture_tty_dump_matches_golden tables_fixture_tty_dump_matches_golden forms_fixture_tty_dump_matches_golden text_align_fixture_tty_dump_matches_golden` exits 0.
- **G04-AC-2** — `fixtures/tty-color.html` renders at 40 columns exactly as the ANSI dump `goldens/tty-color.ansi`. *Verify:* `cargo test --locked --jobs 2 --test tty_color_golden -- --exact --test-threads=2 tty_color_fixture_ansi_dump_matches_golden` exits 0.
- **G04-AC-3** — `fixtures/author-css.html`, `block-in-inline.html`, `details.html`, `entities.html`, `lists.html` and `noscript.html` render at 80 columns exactly as `goldens/author-css.tty.txt`, `block-in-inline.txt`, `details.tty.txt`, `entities.tty.txt`, `lists.tty.txt` and `noscript.tty.txt`. *Verify:* `cargo test --locked --jobs 2 --test author_css_golden --test block_in_inline_golden --test details_golden --test entities_golden --test lists_golden --test noscript_golden -- --exact --test-threads=2 author_css_fixture_tty_dump_matches_golden block_in_inline_fixture_tty_dump_matches_golden details_fixture_tty_dump_matches_golden entities_fixture_tty_dump_matches_golden lists_fixture_tty_dump_matches_golden noscript_fixture_tty_dump_matches_golden` exits 0.
- **G04-AC-4** — `fixtures/media-query.html` renders at 80 columns as `goldens/media-query-wide.tty.txt` and at 40 columns as `goldens/media-query-narrow.tty.txt`. *Verify:* `cargo test --locked --jobs 2 --test media_query_golden -- --exact --test-threads=2 wide_viewport_tty_dump_matches_golden narrow_viewport_tty_dump_matches_golden` exits 0.
- **G04-AC-5** — `fixtures/frames.html`, with its frames fetched through `file://`, renders through `frames::render` at 80 columns exactly as `goldens/frames.tty.txt`. *Verify:* `cargo test --locked --jobs 2 --test frames_golden -- --exact --test-threads=2 frames_fixture_tty_dump_matches_golden` exits 0.
- **G04-AC-6** — `fixtures/link-css.html`, with its external `fixtures/link-css.css`, dumps at 80 columns exactly as `goldens/link-css.tty.txt`. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::dump_text_over_file_fetch_matches_the_link_css_golden` exits 0.
- **G04-AC-7** — Under a dark colour scheme with the theme attribute stamped, `fixtures/color-scheme.html` shows its dark-mode and `prefers-color-scheme: dark` paragraphs and hides its light-mode one; under the light scheme the reverse. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::color_scheme_dark_flag_toggles_visible_text_via_stamped_attribute_and_media_query` exits 0.
- **G04-AC-8** — The binary's `--headless --dump-text` of `basic`, `tables`, `forms`, `frames`, `media-query` (80 and 40 columns), `details`, `noscript`, `entities`, `lists` and `block-in-inline` equals its golden. *Verify:* `CARGO_BUILD_JOBS=2 ./accept.sh --tty-only` prints `PASS A3`, `PASS A3b`, `PASS A3c`, `PASS A3d`, `PASS A3h`, `PASS A3i`, `PASS A3j`, `PASS A3k`, `PASS A3l`, `PASS A3m` and `PASS A3n`.
- **G04-AC-9** — Every test in the ten test files passes. *Verify:* `cargo test --locked --jobs 2 --test tty_golden --test tty_color_golden --test author_css_golden --test block_in_inline_golden --test details_golden --test entities_golden --test lists_golden --test media_query_golden --test noscript_golden --test frames_golden -- --test-threads=2` exits 0.
- **G04-AC-10** — `goldens/m0-hello.txt` is what the i486 binary prints with no arguments under `qemu-i386 -cpu 486`. *Verify:* unpinned (A4 runs only in CI's `accept` job).

## Risks

- A golden only proves stability: it was blessed from a render someone inspected (AGENTS.md
  non-negotiable 4). A change that alters a golden needs that inspection again, never a blind `--bless`.
- The same golden is compared twice, once through the library (`include_str!`, trailing newlines trimmed)
  and once through the binary by `accept.sh`. The two paths differ (the library tests read most fixtures with
  `include_str!` instead of fetching them, and ignore trailing newlines), so they can disagree.
- `fixtures/basic.html` is read by many tests of other nodes; changing it moves several goldens at once
  (`basic.tty.txt`, `basic.png`, `chrome-basic.png`).
- The frames cycle test has a 5 s wall-clock bound.
