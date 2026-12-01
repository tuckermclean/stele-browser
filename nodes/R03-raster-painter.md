# R03 — raster-painter

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | L01, S02, S03, I01, T02, T03, R01 | G02, G05, G06, G07, H05, H08, R10 | L |

**Owns:** `src/backend/raster.rs`

## Purpose

Imported from the code. `stele::backend::raster` paints paint-ordered layout `Fragment`s onto a `&mut dyn
Surface` and encodes a `MemSurface` as PNG. It is the pixel counterpart of R02, used by `--dump-png`,
`--render-fb`, `--x11` and the PNG goldens.

- **`paint(surface, fragments, bg_images, canvas)`** is `paint_at` with no scroll offset. `paint_at` adds
  `y_offset` to every fragment's rect and clip, except a `position: fixed` fragment's (`is_fixed`). Before each
  fragment it sets the surface clip to the fragment's clip (or none); after the last it clears the clip.
  Fragments paint in slice order, so later ones paint over earlier ones.
- **`Box`.** Fills the border box with `background_color` unless its alpha is 0. When `background_image` is
  set and `bg_images` (I03's map, keyed by the raw declared string) holds that image, tiles it across the box
  from the box's top-left, wrapping at the image's edges (no `background-repeat` or `-position`); an empty map
  paints colours only (the `--no-bg-images` switch). Then each `solid` border side whose width rounds to at
  least 1px and whose colour is not fully transparent is filled as its own rect in its own colour: top, bottom,
  left, right. A top border paints even on a zero-height box (the `<hr>` line). Other border styles do not paint.
- **`Text`.** The text goes through T02's `translit::resolve`; an empty result paints nothing. The run starts at
  the rect's `x`, with its baseline at the rect's top plus the fragment's `baseline`, at the size T03's
  `text_render_px` snaps `font-size` to, in the style's `font-weight`. Its ink is the style's `color` repaired
  by S03's `repair_fg` against `effective_background`; when that background is unknown (an image), the colour
  is kept.
- **`effective_background(fragments, i, canvas)`.** Walks back from fragment `i` to the nearest earlier `Box`
  whose rect contains the text's origin and that has a background image (unknown: `None`) or an opaque
  background colour (that colour); transparent boxes are skipped. With none, or an index out of range, it is
  `canvas`.
- **Gap synthesis.** When a `Box` fragment comes between two `Text` runs on the same row (within 1px) and the
  second would start at or before where the first ended (within 0.5px), the second starts 8px after it. Runs
  with no box between them are left as placed.
- **`Image`.** Blitted into its rect (R01 scales it).
- **Totality.** Every box and image rect goes through `to_pixel_rect`, and a text run's position through
  `to_i32`; both turn non-finite values into 0 and clamp to ±1,000,000.
- **`encode_png`.** An 8-bit RGBA PNG of the surface; a surface with a zero dimension encodes as one white
  pixel.

## Tests

The inline module `backend::raster::tests` in `src/backend/raster.rs` (49 tests: backgrounds, borders, the
`<hr>` line, background-image tiling, text position, weight and size, gap synthesis, images, paint order,
degenerate rects, PNG encoding, `effective_background`, contrast repair, `paint_at`). Through the whole
pipeline: `tests/png_golden.rs` and the other PNG goldens (`grid_golden`, `flex_polite_golden`,
`css1_float_golden`, `bg_image_golden`, `images_golden`, `hr_rule_golden`, `kitchen_sink_golden`,
`presentational_golden`, `table_spacing_golden`, `table_border_golden`, `layout_floats`,
`local_img_loading`), `tests/fuzz_totality.rs`, and `accept.sh`'s A5 renders.

## Changes

none: imported

## Gate

- **R03-AC-1** — A `Box` fragment fills its rect with its `background_color`. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::raster::tests::box_fragment_fills_its_background_color` exits 0.
- **R03-AC-2** — A `solid` border paints all four edges in the border colour, and a `none` border paints nothing even with a width. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::raster::tests::solid_border_paints_all_four_edges_in_the_border_color backend::raster::tests::none_style_border_paints_nothing_even_with_nonzero_width` exits 0.
- **R03-AC-3** — A zero-height box with only a solid top border paints a horizontal line. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::raster::tests::zero_height_box_with_only_a_solid_top_border_paints_a_horizontal_rule_line` exits 0.
- **R03-AC-4** — A background image found in the map covers the box, and an empty map paints differently from a populated one. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::raster::tests::box_with_a_resolvable_bg_image_tiles_it_across_the_box_rect backend::raster::tests::empty_bg_images_map_renders_differently_from_a_populated_one` exits 0.
- **R03-AC-5** — A `Text` fragment paints glyph ink, and a bold run paints more ink than a normal one. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::raster::tests::text_fragment_draws_ink_at_the_expected_position backend::raster::tests::bold_font_weight_reaches_the_rasterizer_and_paints_differently_than_normal` exits 0.
- **R03-AC-6** — Two abutting runs separated by a box are pushed apart, and a word split across inline elements, with no box between, is not. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::raster::tests::distinct_flex_items_abutting_with_zero_gap_paint_visibly_separated_glyphs backend::raster::tests::synthesize_gap_rect_is_a_noop_without_a_pending_boundary backend::raster::tests::intra_word_inline_split_paints_with_no_gap` exits 0.
- **R03-AC-7** — An `Image` fragment is blitted into its rect. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::raster::tests::image_fragment_is_blitted_into_its_rect` exits 0.
- **R03-AC-8** — Fragments paint in slice order, so the later one wins where they overlap. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::raster::tests::paint_order_wins_ties_like_the_tty_backend` exits 0.
- **R03-AC-9** — `effective_background` picks the innermost opaque box painted before the text, ignores a box painted after it, and is unknown (`None`) over a box with a background image, even one with its own colour. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::raster::tests::effective_background_nested_boxes_picks_the_innermost_opaque_one backend::raster::tests::effective_background_ignores_a_box_painted_after_the_text backend::raster::tests::effective_background_a_box_with_a_background_image_is_indeterminate backend::raster::tests::effective_background_an_image_box_is_indeterminate_even_with_its_own_background_color_set` exits 0.
- **R03-AC-10** — White text over the white canvas, or over its own box's light background, is repaired to a legible colour, and white text over a background-image box is left as it is. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::raster::tests::paint_repairs_illegible_white_text_over_the_default_white_canvas backend::raster::tests::paint_repairs_white_text_against_its_own_boxs_light_background_not_just_the_canvas backend::raster::tests::paint_leaves_white_text_over_a_background_image_only_box_unrepaired` exits 0.
- **R03-AC-11** — `paint_at` scrolls ordinary fragments by the offset and leaves a fixed fragment, and its clip, in place. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::raster::tests::paint_at_scrolls_ordinary_fragments_but_not_fixed_ones backend::raster::tests::paint_at_does_not_shift_a_fixed_fragments_own_clip` exits 0.
- **R03-AC-12** — `encode_png` round-trips the surface's pixels, and a surface with a zero dimension still encodes as a valid PNG of at least one pixel, not a panic. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::raster::tests::encode_png_round_trips_pixel_data backend::raster::tests::encode_png_on_a_zero_dimension_surface_is_a_blank_pixel_not_a_panic` exits 0.
- **R03-AC-13** — The PNG render of `fixtures/basic.html` matches `goldens/basic.png` pixel for pixel. *Verify:* `cargo test --locked --jobs 2 --test png_golden -- --exact --test-threads=2 basic_fixture_png_matches_golden_pixels` exits 0.
- **R03-AC-14** — A background image wraps at its edges rather than stretching; the synthesized gap is exactly 8px; a text run starts exactly at the rect's `x` with its baseline at the rect's top plus `baseline`; the text size is T03's `text_render_px` snap; a border whose colour is fully transparent, or a background with alpha 0, paints nothing; degenerate rects and an empty fragment list do not panic; coordinates clamp to ±1,000,000; the zero-dimension fallback is exactly one white pixel; `encode_png` is deterministic. *Verify:* unpinned (the tiling test uses a one-colour tile; the gap tests compare against the constant; the text tests only check that some ink is painted; the surface snaps sizes and drops alpha-0 pixels itself; float-to-integer casts saturate; the zero-dimension test checks only for a valid PNG of at least 1x1).

## Risks

- Only `solid` borders paint; `dashed`, `dotted`, `double` and the rest paint nothing. Inline elements get no
  box of their own from layout (L04), so their backgrounds and borders do not paint.
- A background image always tiles from the box's top-left over the whole border box; `background-repeat`,
  `background-position` and `background-size` are not honoured here.
- The synthesized gap moves glyphs away from their laid-out positions, and the shifts add up along a row: in a
  row of abutting boxed items the second moves 8px, the third 16px, and so on. Hit-testing (R06) uses the
  laid-out rects, so it and the painted text can disagree by a multiple of 8px.
- Every PNG golden and A5 render depends on this painter, so a change here changes goldens.
- Issue #119 (animated GIFs in `--x11`) wants a repaint of only an image's rectangle on a frame tick; today
  `paint_at` repaints the whole fragment list.
