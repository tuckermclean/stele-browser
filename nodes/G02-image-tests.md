# G02 — image-tests

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | I01, I02, I03, F01, F02, D02, S06, S07, S08, L01, L05, R01, R03, B02, H05 | B08, G07 | M |

**Owns:** `tests/img_*.rs`, `tests/local_img_loading.rs`, `tests/images_golden.rs`, `tests/bg_image_golden.rs`, `tests/gen_images_fixtures.rs`, `tests/gen_bg_image_fixture.rs`, `fixtures/images*`, `fixtures/p4-*`, `fixtures/bg-*`, `fixtures/data-img.html`, `fixtures/object-*`, `fixtures/image-map-navbar.*`, `goldens/images.png`, `goldens/bg-image.png`, `goldens/data-img.png`, `goldens/object-*`

## Purpose

Imported from the code. The image decoder tests, the image fixtures and their generators, and the
goldens of the documents that load images.

- **Decoder tests** against `stele::img`: `tests/img_dispatch.rs` (`decode_bytes` sniffs PNG, GIF and
  JPEG by magic bytes, honours a correct content-type hint and falls back to sniffing on a wrong or
  unknown one; empty, unknown and malformed bytes are errors), `tests/img_png.rs` (round trips of every
  PNG colour type through the `png` crate's encoder, built in the test; malformed input; oversized
  dimensions refused before allocation), `tests/img_gif.rs` (a 3-frame animated GIF built in the test:
  delays in milliseconds, background and previous disposal, transparency; malformed input; the canvas
  cap) and `tests/img_jpeg.rs` (`fixtures/p4-baseline.jpg` and `fixtures/p4-progressive.jpg`, a 16×16
  image red-ish on the left and blue-ish on the right, by dimensions and sampled colours; a CMYK JPEG,
  `fixtures/p4-cmyk.jpg`, is unsupported; malformed input).
- **`tests/local_img_loading.rs`**: a document in a temporary directory with a relative, nested or
  absolute `file://` `<img src>` and no size attributes fetches and decodes the image, and its fragment
  takes the image's intrinsic size; explicit `width`/`height` still win.
- **Goldens through the library** (800 px viewport, compared by decoded RGBA pixels):
  `tests/images_golden.rs` renders `fixtures/images.html` (a PNG, a JPEG, a GIF, an animated GIF, an
  `align=left` float and an inline image) against `goldens/images.png`; `tests/bg_image_golden.rs`
  renders `fixtures/bg-image.html` (a `.tile` box with a tiled `background-image`, `fixtures/bg-tile.png`)
  against `goldens/bg-image.png`. Both also check that the images decoded rather than fell back.
- **Goldens through the binary**, byte-compared by `accept.sh --tty-only` (B02): A3f
  (`fixtures/images.html` → `goldens/images.png`), A5n (`fixtures/data-img.html` → `goldens/data-img.png`,
  a `data:` image), A5q, A5r and A5s (`fixtures/object-image.html`, `object-fallback.html` and
  `object-nested.html` → `goldens/object-*.png`).
- **Generators**: `tests/gen_images_fixtures.rs` writes `fixtures/images-red.png`, `images-blue.gif` and
  `images-anim.gif`; `tests/gen_bg_image_fixture.rs` writes `fixtures/bg-tile.png`. Both are `#[ignore]`d
  (a plain `cargo test` never runs them) and deterministic: fixed colours (solid squares, and for
  `bg-tile.png` a red square in a 2 px black frame), no timestamps.
- `fixtures/image-map-navbar.html` and `fixtures/image-map-navbar.gif` are a client-side image map
  fixture (an image with three `<area>` links) that no test, `accept.sh` check or golden uses. The GIF is
  a byte-for-byte copy of `fixtures/images-anim.gif` (JOURNAL.md says so, and `cmp` agrees), shown at 48×16.

## Tests

The test files above: `img_dispatch.rs` (10), `img_png.rs` (12), `img_gif.rs` (12), `img_jpeg.rs` (9),
`local_img_loading.rs` (4), `images_golden.rs` (3), `bg_image_golden.rs` (4), and the two ignored
generators. `accept.sh --tty-only` checks A3f, A5n and A5q–A5s. I01, I02 and I03 cite many of them.

## Changes

none: imported

## Gate

- **G02-AC-1** — `decode_bytes` recognises a GIF by its `GIF87a`/`GIF89a` magic with no content-type hint. *Verify:* `cargo test --locked --jobs 2 --test img_dispatch -- --exact --test-threads=2 sniffs_gif_by_magic_with_no_hint` exits 0.
- **G02-AC-2** — A decoded grayscale or grayscale-with-alpha PNG has its gray value copied into R, G and B. *Verify:* `cargo test --locked --jobs 2 --test img_png -- --exact --test-threads=2 round_trips_grayscale_by_replicating_into_rgb_with_full_alpha round_trips_grayscale_alpha_exactly` exits 0.
- **G02-AC-3** — A GIF's frame delays are reported in milliseconds (the format's hundredths of a second times 10). *Verify:* `cargo test --locked --jobs 2 --test img_gif -- --exact --test-threads=2 decodes_all_frames_with_delays_in_milliseconds` exits 0.
- **G02-AC-4** — `fixtures/p4-cmyk.jpg` decodes to `DecodeError::Unsupported`, not to wrong colours or another error. *Verify:* `cargo test --locked --jobs 2 --test img_jpeg -- --exact --test-threads=2 cmyk_jpeg_is_unsupported_not_silently_wrong_colors` exits 0.
- **G02-AC-5** — An `<img>` with a relative, nested-relative or absolute `file://` `src` and no size attributes is fetched and decoded, and laid out at the image's intrinsic size. *Verify:* `cargo test --locked --jobs 2 --test local_img_loading -- --exact --test-threads=2 relative_img_src_with_no_size_attrs_decodes_and_paints_at_an_arbitrary_directory absolute_file_url_img_src_with_no_size_attrs_decodes_and_paints relative_img_src_in_a_nested_subdirectory_decodes_and_paints` exits 0.
- **G02-AC-6** — `fixtures/images.html` renders at 800 px to the pixels of `goldens/images.png`. *Verify:* `cargo test --locked --jobs 2 --test images_golden -- --exact --test-threads=2 images_fixture_png_matches_golden_pixels` exits 0.
- **G02-AC-7** — `fixtures/bg-image.html` renders at 800 px to the pixels of `goldens/bg-image.png`. *Verify:* `cargo test --locked --jobs 2 --test bg_image_golden -- --exact --test-threads=2 bg_image_fixture_png_matches_golden_pixels` exits 0.
- **G02-AC-8** — The binary's `--dump-png` of `fixtures/images.html`, `data-img.html`, `object-image.html`, `object-fallback.html` and `object-nested.html` is byte-identical to its golden. *Verify:* `CARGO_BUILD_JOBS=2 ./accept.sh --tty-only` prints `PASS A3f`, `PASS A5n`, `PASS A5q`, `PASS A5r` and `PASS A5s`.
- **G02-AC-9** — Running `tests/gen_images_fixtures.rs` reproduces `fixtures/images-red.png`, `images-blue.gif` and `images-anim.gif` byte for byte. *Verify:* `cargo test --locked --jobs 2 --test gen_images_fixtures -- --ignored --test-threads=2 && git diff --exit-code -- fixtures/images-red.png fixtures/images-blue.gif fixtures/images-anim.gif` exits 0.
- **G02-AC-10** — Running `tests/gen_bg_image_fixture.rs` reproduces `fixtures/bg-tile.png` byte for byte. *Verify:* `cargo test --locked --jobs 2 --test gen_bg_image_fixture -- --ignored --test-threads=2 && git diff --exit-code -- fixtures/bg-tile.png` exits 0.
- **G02-AC-11** — Every non-ignored test in this node's test files passes. *Verify:* `cargo test --locked --jobs 2 --test img_dispatch --test img_png --test img_gif --test img_jpeg --test local_img_loading --test images_golden --test bg_image_golden -- --test-threads=2` exits 0.
- **G02-AC-12** — `fixtures/image-map-navbar.html` shows `fixtures/image-map-navbar.gif` at 48×16 with `usemap`, over a `<map>` of three rectangular `<area>`s (Home, About, Contact). *Verify:* unpinned (no test, `accept.sh` check or golden uses them).

## Risks

- The generators write into `fixtures/` relative to the current directory. `cargo test` runs a test
  binary from the package root, which is the repository root, so this matters only when a generator's
  binary is run by hand from elsewhere. G02-AC-9 and G02-AC-10 leave the tree clean only while the output
  is unchanged.
- `fixtures/p4-*.jpg` have no generator in the repository: they are binary blobs with no record here of
  how they were made beyond the test comments. `fixtures/image-map-navbar.gif` is a copy of
  `fixtures/images-anim.gif`, so rerunning `gen_images_fixtures` does not update it.
- The image map fixture came in with PR #104 (client-side image maps) without a golden or an `accept.sh` check.
- The library tests compare decoded pixels and `accept.sh` compares bytes, so a PNG encoder change can
  fail A3f while `images_golden` still passes.
