# R01 — surface

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | S02, I01, T03 | G02, G03, G05, G06, G07, H01, H04, H05, R02, R03, R04, R05 | M |

**Owns:** `src/surface/`

## Purpose

Imported from the code. `stele::surface` is the drawing seam every pixel backend shares, and `MemSurface` is
the in-memory RGBA surface that the PNG goldens, `--dump-png`, `--render-fb` and `--x11` paint into.

- **Types.** `Color` is a straight-alpha RGBA colour (`TRANSPARENT`, `BLACK`, `WHITE`, `rgb`, `rgba`), and it
  is the colour type of the whole crate (style, layout and the shell use it too; the text module does not).
  `Rect` is an integer pixel rectangle (origin top-left, `i32` position, `u32` size). `TextRun` is a positioned
  run of text: its `x`, its `baseline`, its `size_px`, its `color` and its `FontWeight`.
- **`Surface` trait.** `size`, `put_pixel` (alpha-blended), `fill_rect`, `blit` (an `RgbaImage` scaled to a
  rect), `draw_text` and `set_clip` (a no-op by default). There is no pixel read.
- **`MemSurface`.** `new(w, h, bg)` fills the surface with `bg`; `bytes()` gives the row-major RGBA8 buffer.
  `put_pixel` is the single choke point: it drops a pixel outside the surface or outside the clip rectangle,
  writes an opaque colour as is, blends any other non-zero alpha by straight-alpha source-over (the
  destination alpha becomes the larger of the two), and ignores alpha 0. `fill_rect` clips the rect to the
  surface and puts every pixel through `put_pixel`.
- **`blit`.** Scales the image nearest-neighbour to the target rect and blends each source pixel through
  `put_pixel`. A zero-sized image or target is a no-op. Coordinates are widened to `i64` and the loop is
  bounded by the surface, so a huge target rect costs only the visible area. A pixel past the end of a short
  pixel buffer is skipped.
- **`draw_text`.** Draws the run glyph by glyph from T03's `TerminusFont` at the bucket `size_px` snaps to,
  in the run's weight (bold has its own glyph table) and colour. Each glyph's row `ascent` sits on the
  baseline, so its cell spans `[baseline - ascent, baseline - ascent + cell_h)`. The pen advances by the
  bucket's cell width (the advance of `' '`). An empty run or a colour with alpha 0 draws nothing. A glyph
  whose box lies wholly off the surface is skipped before its pixel loop; the cell is clamped to 16x32.

## Tests

The inline module `surface::mem::tests` in `src/surface/mem.rs` (24 tests: fills, clipping, blending, glyph
placement and advance, bold, the 32px bucket, blit scaling and its degenerate cases). Every PNG golden in
`tests/` (`png_golden`, `grid_golden`, `bg_image_golden`, `images_golden`, ...) paints into a `MemSurface`.

## Changes

none: imported

## Gate

- **R01-AC-1** — `fill_rect` paints exactly its rect, opaque, into the row-major RGBA bytes, and leaves the neighbouring pixel at the background. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 surface::mem::tests::fill_and_readback_is_opaque` exits 0.
- **R01-AC-2** — `put_pixel` outside the surface changes nothing. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 surface::mem::tests::out_of_bounds_pixels_are_ignored` exits 0.
- **R01-AC-3** — With a clip rectangle set, a larger `fill_rect` paints only the overlap. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 surface::mem::tests::set_clip_restricts_fill_rect_to_the_clip_rectangle` exits 0.
- **R01-AC-4** — A semi-transparent source pixel is blended over the destination, not written as is. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 surface::mem::tests::blit_alpha_blends_a_semi_transparent_source_over_the_background` exits 0.
- **R01-AC-5** — A glyph's top sits at `baseline - ascent` (row 4 for a 16px glyph on baseline 16), not at `baseline - cell_h`. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 surface::mem::tests::draw_text_paints_a_native_size_glyph_bottom_aligned_to_the_baseline` exits 0.
- **R01-AC-6** — The pen moves on between characters, so two identical glyphs paint exactly twice the ink of one. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 surface::mem::tests::draw_text_advances_by_the_font_cell_width_between_chars` exits 0.
- **R01-AC-7** — A glyph of the 32px bucket paints its full 16-pixel width. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 surface::mem::tests::draw_text_at_the_32px_bucket_paints_the_native_wide_glyph_without_truncation` exits 0.
- **R01-AC-8** — A bold run paints different pixels from a normal one. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 surface::mem::tests::draw_text_bold_vs_normal_weight_paints_different_pixels` exits 0.
- **R01-AC-9** — Glyph pixels are painted in the run's colour. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 surface::mem::tests::draw_text_respects_run_color` exits 0.
- **R01-AC-10** — `blit` scales the image nearest-neighbour to fill the target rect. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 surface::mem::tests::blit_scales_the_image_nearest_neighbor_to_fill_the_target_rect` exits 0.
- **R01-AC-11** — `blit` of a zero-width image is a no-op, and an image whose pixel buffer is too short paints what it has without panicking. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 surface::mem::tests::blit_with_zero_width_image_is_a_no_op surface::mem::tests::blit_with_a_truncated_pixel_buffer_skips_out_of_range_pixels_without_panicking` exits 0.
- **R01-AC-12** — An empty run, or a colour with alpha 0, draws nothing; a glyph wholly off the surface is skipped before its pixel loop; a run at a degenerate or huge `size_px`, or off the surface, does not panic; `blit` clips a target rect that overhangs the surface or is huge; the destination alpha after a blend is the larger of the two; the pen advances by exactly the bucket's cell width. *Verify:* unpinned (the early returns and the off-surface skip only save work that `put_pixel` would also discard, so their tests pass without them; the advance test only checks that two glyphs do not overlap).

## Risks

- `Color` is the colour type of style, layout and the shell: `src/style/computed.rs` (S02), `contrast.rs` (S03),
  `value.rs` (S04), `cascade.rs` (S06), `src/layout/box_tree.rs` (L05), `src/browser.rs` and `src/main.rs`
  import it, and so do the tests of S05, S07, S08, L01, I02 and I03. None of those nodes lists R01 in its deps.
  S02 cannot, because R01 depends on S02's `FontWeight` and the edge would be a cycle; the others were mapped
  before R01. A change to `Color` changes those modules too.
- `Surface` has no pixel read, so a painter cannot learn what lies under a pixel; R03 passes the canvas
  colour in for that reason.
- `draw_text` assumes a monospace font: it measures the advance once per run from `' '`.
- The PNG goldens are byte-compared against what this surface paints, so a change to blending, glyph
  placement or scaling changes every PNG golden and A5 render.
