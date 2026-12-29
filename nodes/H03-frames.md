# H03 — frames

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | D01, D02, D03, F01, S02, S05, S06, S07, S08, L01, L05, R02 | G04, H01, H05, R11 | M |

**Owns:** `src/frames.rs`

## Purpose

Imported from the code. `frames` renders an HTML 4.01 `<frameset>` document as a tty text grid, on top of
the single-document pipeline: each `<frame src>` is its own fetch, parse, cascade, box tree, layout and
tty render, copied into its cell of the parent grid with `TextGrid::blit`. Only `--headless --dump-text`
(H05) routes a frameset here; the other output modes do not use it.

- **`find_frameset(dom)`** returns the first `<frameset>` reachable from the root, searching at most
  `dom_util::DEPTH_CAP` deep, or `None` (an empty DOM has none).
- **`render(base_url, dom, frameset_id, cols, scheme)`** lays the frameset out over `cols` columns and a
  24-row region (8x16 px cells). The grid's size comes from the track sizes alone: a frame whose content
  is taller than its row is clipped at the row's edge, never grown. No border is drawn between frames,
  and `<noframes>` is never rendered.
- **Track sizing** (`rows`, `cols`): each comma-separated entry is pixels (`100`), a percentage (`30%`)
  or a star weight (`*`, `2*`). Fixed tracks are taken first, percentages are of what is left after
  them (not of the whole), and star tracks share the rest by weight. An absent attribute is one track
  over the whole axis. An empty, unparseable or negative entry is a `1*` track. At most 32 tracks are
  read per axis, and a value is capped at 100,000. A zero, negative or non-finite total gives zero-size
  tracks.
- **Cells** are filled in row-major order from the frameset's `<frame>` and `<frameset>` children; a
  cell with no child stays blank. A nested `<frameset>` recurses. A `<frame>` without `src` shows
  `[<name>]` (or `[frame]`), a fetch failure `[frame unavailable]`, and a `src` already on the current
  fetch path (a plain string compare of the resolved URL) `[frame cycle]`.
- **Bounds**: nesting stops at depth 6 (`[frame depth limit]`), the whole tree visits at most 128 cells
  (`[frame budget exhausted]`; nested framesets and `src`-less frames count too), and cells are rendered and blitted one at a time, so at most one child
  grid is alive at once. A frame document is rendered with its own author style sheets (S08), without
  images.

## Tests

The inline module `frames::tests` in `src/frames.rs` (22 tests: track sizing, frameset detection, cell
placement, placeholders, the depth, width and cycle bombs, zero columns, a frame's own `<link>` sheet) and
`tests/frames_golden.rs` (3 tests: `fixtures/frames.html` against `goldens/frames.tty.txt`, an ordinary
document is not a frameset, a cross-document cycle ends within 5 seconds).

## Changes

none: imported

## Gate

- **H03-AC-1** — `find_frameset` finds a frameset under the root, and none in an ordinary or an empty document. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 frames::tests::finds_a_frameset_reachable_from_the_root frames::tests::ordinary_document_has_no_frameset frames::tests::empty_dom_has_no_frameset` exits 0.
- **H03-AC-2** — Fixed tracks are taken first and star tracks share the remainder by weight; percentages split the region when there is no fixed track; an absent attribute is one full track. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 frames::tests::fixed_then_star_splits_the_remainder frames::tests::percentages_split_the_full_region_when_there_are_no_fixed_tracks frames::tests::star_weights_split_proportionally frames::tests::absent_attribute_is_a_single_100_percent_track` exits 0.
- **H03-AC-3** — Malformed, empty and whitespace-only entries become `1*` tracks. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 frames::tests::malformed_entries_fall_back_to_a_star_track frames::tests::empty_and_whitespace_entries_fall_back_to_star_tracks` exits 0.
- **H03-AC-4** — A zero, negative or NaN total gives zero-size tracks; the track count and a track's value are capped. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 frames::tests::zero_or_nonfinite_total_never_divides_by_zero frames::tests::absurd_track_counts_are_capped_not_a_panic frames::tests::absurdly_large_single_track_value_is_bounded` exits 0.
- **H03-AC-5** — Two frames on a `cols` split land side by side at their column offsets, and on a `rows` split on separate rows. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 frames::tests::two_side_by_side_placeholder_frames_land_in_the_expected_columns frames::tests::two_stacked_placeholder_frames_land_on_separate_rows` exits 0.
- **H03-AC-6** — A frame without `src` shows its name as `[<name>]`, and a frame whose `src` cannot be fetched shows a placeholder. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 frames::tests::missing_src_renders_a_named_placeholder_not_a_panic frames::tests::unresolvable_scheme_src_renders_a_placeholder_not_a_panic` exits 0.
- **H03-AC-7** — A wide frame bomb is cut off by the 128-frame budget with `[frame budget exhausted]`. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 frames::tests::wide_frame_bomb_is_bounded_by_max_total_frames` exits 0.
- **H03-AC-8** — A frameset whose two documents frame each other finishes within 5 seconds, showing a placeholder, rather than recursing without end. *Verify:* `cargo test --locked --jobs 2 --test frames_golden -- --exact --test-threads=2 cross_document_frameset_cycle_terminates_promptly_not_a_hang` exits 0.
- **H03-AC-9** — Zero columns give an empty grid. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 frames::tests::zero_cols_yields_an_empty_grid_not_a_panic` exits 0.
- **H03-AC-10** — A frame document fetches and applies its own `<link>` style sheet, and a later `<style>` still wins a source-order tie. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 frames::tests::a_frame_document_fetches_and_applies_its_own_link_stylesheet` exits 0.
- **H03-AC-11** — `fixtures/frames.html` renders at 80 columns exactly as `goldens/frames.tty.txt`, so no border is drawn between its frames and its `<noframes>` text is not rendered, and `fixtures/basic.html` is not a frameset. *Verify:* `cargo test --locked --jobs 2 --test frames_golden -- --exact --test-threads=2 frames_fixture_tty_dump_matches_golden ordinary_fixture_is_not_routed_through_the_frames_renderer` exits 0.
- **H03-AC-12** — The exact placeholder texts `[frame]`, `[frame unavailable]`, `[frame cycle]` and `[frame depth limit]`; the same-URL cycle check and the depth limit of 6 each on their own (the tests pass while either one, or the frame budget, still bounds the recursion); a self-referential frame and a deep in-document nest finishing (`frames::tests::self_referential_frame_src_is_a_bounded_cycle_placeholder`, `deeply_nested_frameset_bomb_is_bounded_by_max_frame_depth` and `cyclic_two_document_frame_bomb_does_not_hang` still pass with every bound removed); percentages taken of what is left after fixed tracks; rows clipped rather than grown. *Verify:* unpinned (the tests check only for a `[` marker, a `[fram` prefix, `[nav]` or the budget text; the golden has none of these placeholders, no percentage track and no frame taller than its row).

## Risks

- The cycle check compares URL strings without normalization; the depth limit is the backstop.
- Fixed tracks are not scaled down when they add up to more than the region. Columns past the region's
  width are clipped; rows are not: the grid grows to the fixed rows' total (`rows="1000,*"` in the 24-row
  region gives a 63-row grid), up to `TextGrid`'s 10,000-row clamp.
- The 24-row region is fixed; the frame grid does not follow the terminal's height, and the interactive
  tty shell (H05's `run_browser`) does not route framesets here at all.
- `scrolling`, `noresize`, `marginwidth`, `marginheight` and `frameborder` are read by no code.
