# R02 — tty-backend

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | L01, S02, T02, R01 | G04, G05, G06, G07, H01, H03, H04, H05, H07, H08, R08, R09, R10, R11 | L |

**Owns:** `src/backend/tty.rs`, `src/backend/mod.rs`

## Purpose

Imported from the code. `stele::backend::tty` renders paint-ordered layout `Fragment`s onto a character grid,
which `--headless --dump-text`, the interactive tty shell and the frames compositor print. `src/backend/mod.rs`
declares the six backend modules (`address_edit`, `chrome`, `fb`, `raster`, `tty`, `x11`).

- **Cell mapping.** Cells are 8x16 layout pixels (`CELL_W`, `CELL_H`, the 16px Terminus cell).
  `cell_index` maps a coordinate to `round(v / cell)`, with non-finite and negative values at 0 and huge ones
  capped. A fragment lands at the cell of its rect's top-left: the line box's top, not the baseline.
- **`render(fragments, cols)`.** `cols` is clamped to `MAX_GRID_COLS` (2,000); `cols == 0` gives an empty
  grid. The grid is as tall as the lowest fragment bottom of any kind, capped at `MAX_GRID_ROWS` (10,000).
  Fragments are drawn in slice order, so a later one overwrites an earlier one in the same cell.
  - A `Text` fragment writes its text, after T02's `translit::resolve`, one column per `char`, clipped at the
    right edge. Each written cell takes the style's `color` as its `fg` and keeps its `bg`.
  - An `Image` fragment writes the marker `[img]` and leaves `fg` alone.
  - A `Box` fragment sets the `bg` of the cells it covers to its `background_color` unless that is fully
    transparent. A box whose only solid border (at least 1px) is the top one draws a `─` rule across its
    width in the border colour (the `<hr>` case). A `table` or `table-cell` box with any solid border draws
    `─` and `│` lines on its bordered sides and `┌┐└┘` corners; under `border-collapse: collapse` the right
    line moves one column right, onto the shared grid line. Any other bordered box draws no border.
  - **Gap synthesis.** When a `Box` fragment comes between two `Text` runs on the same row and the second run
    would start at or before the column where the first ended, it starts one column after it instead. Runs
    with no box between them (one word split across inline elements) are left as placed.
- **`TextGrid`.** `blank(cols, rows)` (clamped, empty for a zero dimension), `rows_len`, `blit` (copies a grid
  at a cell offset, clipped), and the crate-private `cols`, `get`, `set` and `window` (a row range, padded
  with blank rows). `to_text` joins the rows' characters with `\n`, trimming trailing spaces and trailing
  blank rows; it ignores colour.
- **`to_ansi`.** The same grid with 24-bit SGR escapes, one escape where the resolved colours change, and a
  reset at the end of every row. A cell on no author background defers to the terminal's default colours
  (`39`/`49`) when its `fg` is unset, near-black (luminance below 0.15) or near-white (above 0.85), and keeps
  a mid-tone `fg`. A cell on an opaque author background keeps that background and its `fg` (black or white
  by the background's luminance when unset) only when their contrast is at least 4.5:1; otherwise the `fg`
  becomes black or white. Luminance is the brief's simplified, not gamma-corrected, formula.

## Tests

The inline module `backend::tty::tests` in `src/backend/tty.rs` (62 tests: cell mapping, clipping, overwrite
order, `to_text`, the image marker, box backgrounds, the `<hr>` rule, table grid lines, colour, `to_ansi` and
its colour resolution, totality, `TextGrid`, gap synthesis). Through the whole pipeline: `tests/tty_golden.rs`
and the other `--dump-text` goldens (`entities_golden`, `lists_golden`, `table_border_golden`,
`tty_color_golden`, `media_query_golden`, `noscript_golden`, `details_golden`, `block_in_inline_golden`,
`author_css_golden`), `tests/fuzz_totality.rs`, and `accept.sh`'s A3.

## Changes

none: imported

## Gate

- **R02-AC-1** — A run at layout position (8, 16) lands at row 1, column 1, and runs at y 0 and 16 land on rows 0 and 1. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::single_text_run_lands_at_the_expected_cell backend::tty::tests::two_runs_on_different_lines_land_on_different_rows` exits 0.
- **R02-AC-2** — Where two fragments overlap, the later one wins the cell. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::overlapping_runs_the_later_fragment_wins` exits 0.
- **R02-AC-3** — Text clips at the grid's right edge instead of wrapping or panicking. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::text_clips_at_the_right_edge_instead_of_wrapping_or_panicking` exits 0.
- **R02-AC-4** — `to_text` trims trailing spaces on each row and drops trailing blank rows, so an all-blank grid is the empty string. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::to_text_trims_trailing_spaces_per_row_and_trailing_blank_rows backend::tty::tests::window_starting_past_the_grids_end_is_all_blank_not_a_panic` exits 0.
- **R02-AC-5** — An `Image` fragment renders as `[img]`. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::image_fragment_renders_a_compact_placeholder_marker` exits 0.
- **R02-AC-6** — A box's opaque `background_color` becomes the `bg` of the cells it covers. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::box_fragment_bg_fills_the_covered_cells` exits 0.
- **R02-AC-7** — A box whose only solid border is the top one draws a `─` rule across its width; a box bordered on all four sides draws none. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::sole_solid_top_border_draws_a_horizontal_rule_across_the_box_width backend::tty::tests::full_four_side_solid_border_draws_no_tty_rule_regression_guard` exits 0.
- **R02-AC-8** — A bordered table cell draws `─`/`│` grid lines, a fully bordered table box under `border-collapse: collapse` draws all four sides with `┌┐└┘` corners and its right line one column past its last cell, and a non-table box with the same borders draws no grid characters. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::bordered_table_cell_draws_box_drawing_grid_lines backend::tty::tests::fully_bordered_table_box_draws_all_four_grid_sides_with_corners backend::tty::tests::non_table_box_with_a_table_like_border_still_draws_no_grid_chars` exits 0.
- **R02-AC-9** — A text cell takes its `fg` from the text's `color` and keeps the `bg` its box painted. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::text_fragment_sets_fg_from_its_own_style_color backend::tty::tests::text_over_a_colored_box_keeps_the_boxs_bg` exits 0.
- **R02-AC-10** — `to_ansi` emits a colour escape only where the colours change and a reset at the end of the row, and a uniformly coloured row has exactly one colour escape. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::to_ansi_emits_run_length_optimized_escapes_with_reset_at_line_end backend::tty::tests::to_ansi_uniformly_colored_line_emits_exactly_one_escape` exits 0.
- **R02-AC-11** — On no author background, near-white text defers to the terminal's default `fg` and a mid-tone link colour is kept; on an author background, a `fg` below 4.5:1 contrast is forced to white on a dark background and to black on a light one. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::resolve_near_white_text_on_transparent_bg_falls_back_to_terminal_default_fg backend::tty::tests::resolve_chromatic_link_color_on_transparent_bg_passes_through backend::tty::tests::resolve_hostile_dark_on_dark_is_forced_to_white_on_the_authors_own_bg backend::tty::tests::resolve_light_card_text_is_forced_to_black_when_the_authors_own_gray_falls_short_of_4_5_to_1` exits 0.
- **R02-AC-12** — Two abutting runs separated by a box get exactly one synthesized space between them; a word split across inline elements, with no box between, gets none. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::distinct_flex_items_abutting_with_zero_gap_get_exactly_one_synthesized_space backend::tty::tests::intra_word_inline_split_gets_no_synthesized_space` exits 0.
- **R02-AC-13** — The grid grows to hold a fragment 20 rows down the document, not one screen. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::grid_height_covers_the_full_document_not_just_one_screen` exits 0.
- **R02-AC-14** — `TextGrid::blit` places a grid at the given cell offset, and `window` crops a range of rows. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::blit_places_a_grid_at_the_given_cell_offset backend::tty::tests::window_crops_a_sub_range_of_rows_at_the_same_width` exits 0.
- **R02-AC-15** — Text goes through `translit::resolve` before it is written, so a character the font lacks is transliterated or dropped. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::tty::tests::write_marker_transliterates_and_skips_via_the_shared_translit_seam` exits 0.
- **R02-AC-16** — The `--dump-text` renders of `fixtures/basic.html`, `fixtures/tables.html` and `fixtures/forms.html` match their goldens in `goldens/`. *Verify:* `cargo test --locked --jobs 2 --test tty_golden -- --exact --test-threads=2 basic_fixture_tty_dump_matches_golden tables_fixture_tty_dump_matches_golden forms_fixture_tty_dump_matches_golden` exits 0.
- **R02-AC-17** — Coordinates round to the nearest cell rather than flooring; `cols` is clamped to 2,000 and rows to 10,000; `cols == 0` and an empty fragment list give an empty grid; degenerate rects do not panic; a box whose bottom is lower than every text row still sets the grid's height; a fully transparent box background leaves the cells' `bg` as it was; an unstyled cell, or an unset `fg` on a concrete background, resolves as described. *Verify:* unpinned (the tests place fragments at exact cell multiples; writing a transparent `bg` over the grid's transparent default changes nothing a test sees; no test pins the clamps' values).

## Risks

- One column per character whatever the font size: a 32px heading's run starts at the right cell but walks
  one column per character, so runs of different sizes on one line drift apart (a known limitation in the
  code, I2 of the P7 review).
- Borders draw only in the two narrow cases above; an ordinary bordered `<div>` shows no border in text mode.
- The synthesized gaps add up along a row, one column per gap, because the next run is measured from where the
  shifted run ended. The tty shell's link hit-test (`src/browser.rs`) uses the laid-out rects, so it and the
  printed text can disagree by that many columns.
- The module doc still says the block pipeline paints a `Replaced` box as a plain `Box`, which is stale: L04
  emits `Image` fragments for decoded images today.
- `CELL_W`, `CELL_H`, `cell_index`, `Cell` and `TextGrid`'s crate-private methods are used by `src/frames.rs`
  and `src/browser.rs`, which are mapped later (the shell area); changing them changes the frames compositor
  and the tty shell.
- Every `--dump-text` golden and `accept.sh`'s A3 depend on this mapping, so a change here changes goldens.
