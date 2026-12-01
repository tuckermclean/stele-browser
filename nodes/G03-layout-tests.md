# G03 — layout-tests

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | D01, D02, S02, S06, I01, L01, L02, L03, L04, L05, R01, G04 | none | M |

**Owns:** `tests/layout_*.rs`, `tests/table_grid.rs`

## Purpose

Imported from the code. The geometry tests of the layout engine, against the library's public API. They
assert rectangles and fragment order, not pixels, and need no golden.

- **`tests/layout_block.rs`**: hand-built `LayoutNode` trees through `layout::layout`: nested margin,
  padding and border rectangles; auto width and content height; vertical margin collapsing between block
  siblings (the larger margin wins; a border, padding, a flex column, a float or a table row prevents it);
  replaced boxes at their intrinsic size; the viewport clamp and `overflow: hidden` at the root; flex rows
  (`gap`, `flex-grow`, `justify-content: space-between`); grid (`fr` columns, `repeat`, `auto-fill` with
  `minmax`, `gap`); positioned children painted after static ones, in `z-index` then source order; and
  totality on zero, negative and non-finite sizes and very deep trees.
- **`tests/layout_block_floats.rs`**: HTML snippets through parse, cascade, box tree and layout:
  block-level `float` and `clear` (two left floats side by side, a right float at the right edge, `clear:
  both` below both floats, nested floats against the inner width, content-box sizing of floats).
- **`tests/layout_floats.rs`**: inline replaced images: an `align=left` image at the left edge with text
  beside it, a non-floated image on the text's line, many floats and oversized images without a hang or
  panic.
- **`tests/layout_integration.rs`**: `fixtures/basic.html` (G04) through parse, cascade and layout:
  headings above paragraphs without overlap, finite fragments at a narrow and a degenerate viewport.
- **`tests/layout_table.rs`**: tables through `layout::layout`: column alignment across rows, `colspan`
  and `rowspan` boxes spanning the summed tracks, `border-spacing` (8 px by default), collapsed borders,
  cell padding, border-box sizing of cells, and totality on empty, ragged, huge-span, deeply nested and
  very wide tables.
- **`tests/table_grid.rs`**: `layout::table_layout::place_grid`'s auto-placement: row groups flattened into
  one grid, `colspan`, a `rowspan` reserving its column in the next row, ragged and empty rows, huge spans
  clamped, stray children skipped, the row count capped at 4096.

## Tests

The files above: `layout_block.rs` (35), `layout_block_floats.rs` (11), `layout_floats.rs` (7),
`layout_integration.rs` (3), `layout_table.rs` (24), `table_grid.rs` (10). L01–L05 cite many of them.

## Changes

none: imported

## Gate

- **G03-AC-1** — Two adjacent block siblings' vertical margins collapse to the larger one. *Verify:* `cargo test --locked --jobs 2 --test layout_block -- --exact --test-threads=2 adjacent_block_siblings_collapse_to_the_larger_margin` exits 0.
- **G03-AC-2** — Two `float: left` block siblings sit side by side, not stacked. *Verify:* `cargo test --locked --jobs 2 --test layout_block_floats -- --exact --test-threads=2 two_float_left_siblings_sit_side_by_side_not_stacked` exits 0.
- **G03-AC-3** — In `<p><img align="left" width="40" height="40">some wrapping text here</p>` at 200 px, the image box sits at the content box's left edge at 40×40, and no text in its vertical band starts left of its right edge. *Verify:* `cargo test --locked --jobs 2 --test layout_floats -- --exact --test-threads=2 img_align_left_floats_and_text_wraps_around_it` exits 0.
- **G03-AC-4** — A `colspan="2"` cell's box spans the summed width of its two columns plus the 8 px border spacing between them. *Verify:* `cargo test --locked --jobs 2 --test layout_table -- --exact --test-threads=2 colspan_cell_box_spans_summed_column_width` exits 0.
- **G03-AC-5** — `place_grid` skips the column a `rowspan` cell occupies in the next row. *Verify:* `cargo test --locked --jobs 2 --test table_grid -- --exact --test-threads=2 rowspan_cell_reserves_column_in_next_row` exits 0.
- **G03-AC-6** — Every test in the six files passes. *Verify:* `cargo test --locked --jobs 2 --test layout_block --test layout_block_floats --test layout_floats --test layout_integration --test layout_table --test table_grid -- --test-threads=2` exits 0.
- **G03-AC-7** — An `align="left"` image is laid out as a float: with `width="9999"` in a 150 px viewport its box is clamped to at most 150 px wide, and the paragraph's text still renders. *Verify:* `cargo test --locked --jobs 2 --test layout_floats -- --exact --test-threads=2 float_wider_than_container_clamps_and_does_not_panic` exits 0.

## Risks

- G03-AC-6 is as strong as the tests it runs; the scratch checks broke only the behaviours named in
  G03-AC-1 to G03-AC-5 and G03-AC-7.
- G03-AC-3's test cannot tell a float from an inline image at the start of the line: it still passes with
  the `align` float hint removed. G03-AC-7's test is the one that fails then.
- Two tests in `layout_table.rs` bound their run time with a wall-clock limit (the wide table past the
  measurement cap, and the large table under it); a slow or loaded machine can fail them without a
  regression. `table_grid.rs`'s many-rows test bounds the grid's size, not the time.
- `layout_integration.rs` asserts ordering and non-overlap on `fixtures/basic.html`; a change to that
  fixture (G04) can change what it checks.
