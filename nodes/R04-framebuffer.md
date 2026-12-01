# R04 — framebuffer

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | R01 | H05, R08 | S |

**Owns:** `src/backend/fb.rs`

## Purpose

Imported from the code. `stele::backend::fb` puts a painted `MemSurface` on a Linux framebuffer console
(`--render-fb`), with `std` only: no ioctl, no mmap and no `unsafe`. The geometry comes from sysfs text files
and the pixels go to the device in one sequential write.

- **`parse_fb_info(virtual_size, bits_per_pixel, stride)`** reads the three sysfs values (each trimmed):
  `virtual_size` as exactly two comma-separated integers `W,H`, the others as integers. Anything else is an
  `FbError::Parse`.
- **`read_fb_info_from(dir)`** reads `virtual_size`, `bits_per_pixel` and `stride` from `dir`; a missing or
  unreadable file is an `FbError::Io`. `read_fb_info()` does it for `/sys/class/graphics/fb0`.
- **`convert_to_fb_bytes(rgba, w, h, info)`** returns `height * stride` bytes, zero-filled. 32 bpp writes
  `B, G, R, 0` per pixel (BGRX, the alpha is dropped); 16 bpp writes RGB565 little-endian. Any other depth is
  `FbError::UnsupportedBpp`. The copy is clipped to the smaller of the surface and the framebuffer and to the
  pixels that fit in a stride, so a larger surface is cut and a smaller one leaves the rest zero. A buffer too
  large for the target's address space is `FbError::GeometryTooLarge`.
- **`write_to_device(path, bytes)`** opens an existing device for writing (it never creates one) and writes all
  the bytes; any failure is an `FbError::Io`.
- **`render_to_device(surface, sysfs_dir, device)`** reads the geometry, converts and writes.
  `DEFAULT_SYSFS_DIR` and `DEFAULT_DEVICE_PATH` name the real `fb0`.

## Tests

The inline module `backend::fb::tests` in `src/backend/fb.rs` (21 tests: parsing, reading from a scratch sysfs
directory, both pixel formats, padding and clipping, unsupported depths, writing to a scratch device file, and
the end-to-end path). No test touches the real `/sys/class/graphics/fb0` or `/dev/fb0`.

## Changes

none: imported

## Gate

- **R04-AC-1** — The sysfs values are trimmed before they are parsed, so trailing newlines are accepted. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::fb::tests::parse_fb_info_trims_trailing_newlines_like_real_sysfs_files` exits 0.
- **R04-AC-2** — A `virtual_size` that is not exactly two integers (`garbage`, empty, one field, three fields) is an error. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::fb::tests::parse_fb_info_rejects_garbage_virtual_size` exits 0.
- **R04-AC-3** — `read_fb_info_from` reads the width, height, depth and stride from the three files of a sysfs directory. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::fb::tests::read_fb_info_from_reads_real_files_from_a_tmp_dir` exits 0.
- **R04-AC-4** — At 32 bpp each pixel becomes `B, G, R, 0`. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::fb::tests::convert_32bpp_produces_exact_bgrx_bytes_no_padding` exits 0.
- **R04-AC-5** — At 16 bpp each pixel becomes RGB565, little-endian. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::fb::tests::convert_16bpp_produces_exact_rgb565_bytes_no_padding` exits 0.
- **R04-AC-6** — Rows start at multiples of the stride, with zero padding after a narrower surface; a surface larger than the framebuffer, or rows wider than the stride, are clipped rather than overflowing. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::fb::tests::convert_pads_rows_when_surface_is_narrower_than_stride backend::fb::tests::convert_clips_a_surface_larger_than_the_framebuffer_instead_of_overflowing backend::fb::tests::convert_stride_narrower_than_full_row_clips_the_row_rather_than_overflowing` exits 0.
- **R04-AC-7** — A depth of 24 bpp is `UnsupportedBpp(24)`, not a panic. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::fb::tests::convert_unsupported_bpp_is_a_clean_err` exits 0.
- **R04-AC-8** — `write_to_device` writes exactly the given bytes to the device file. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::fb::tests::write_to_device_to_a_writable_tmp_file_succeeds_and_writes_the_exact_bytes` exits 0.
- **R04-AC-9** — `render_to_device` reads a scratch sysfs directory, converts the surface and writes the expected bytes to a scratch device file. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::fb::tests::render_to_device_end_to_end_with_tmp_sysfs_and_a_writable_tmp_device_succeeds` exits 0.
- **R04-AC-10** — A missing sysfs directory or file, garbage in a file, a garbage depth or stride, and a missing device are clean errors, not panics; `write_to_device` never creates the device; `GeometryTooLarge` guards a buffer the target cannot address. *Verify:* unpinned (not checked with a scratch edit in this mapping; `GeometryTooLarge` has no test).

## Risks

- Only 32 bpp (BGRX) and 16 bpp (RGB565) are handled, and the byte orders are assumed, not read from the
  framebuffer's bitfield description.
- Every call writes the whole framebuffer in one sequential write: no mmap, no partial redraw. It suits the
  one-shot `--render-fb`, not an interactive shell.
- `read_fb_info` and `--render-fb` against the real device have no test, by design.
- The owner has decided to move this backend to Protolith's `fbdev` (issue #131, which settles `SPEC.md`'s
  D1); this node maps the code as it is today.
