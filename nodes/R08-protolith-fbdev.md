# R08 — protolith-fbdev

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| render | B01, R02, R07, H05 | H07, R11 | M |

**Owns:** `tests/render_fb.rs`
**Resolves:** #131

## Purpose

The second node of the protolith migration (issue #131; R07 added the dependency). `src/backend/fb.rs` (R04,
602 lines, 21 in-module tests) is Stele's own Linux framebuffer output behind `--headless --render-fb`: geometry
from sysfs, BGRX 32 bpp and RGB565 16 bpp conversion with stride padding and clipping, and one sequential write
to the device. `protolith::fbdev` does the same (`Framebuffer::open`, `open_paths`, `present`, 32, 24 and 16 bpp
from `bits_per_pixel`). This node draws `--render-fb` through `protolith::fbdev` and deletes `fb.rs`. After R07
the `--x11` path no longer uses `fb.rs`'s conversion, so `--render-fb` is its last user.

## Tests

- `tests/render_fb.rs` (new): renders a fixture through `--render-fb` to a fake framebuffer (a temporary sysfs
  directory with `virtual_size`, `bits_per_pixel`, `stride` and a regular file as the device) and compares the
  device bytes with the `--dump-png` render of the same fixture at the same width, converted to BGRX 32 bpp and
  to RGB565 16 bpp. The test needs a way to name the device and its sysfs directory (an environment variable
  read by the binary, or a library function), the node's choice.
- Red target: `cargo test --locked --jobs 2 --test render_fb -- --test-threads=2`.

## Changes

1. `--render-fb` opens the framebuffer and presents the rendered surface through `protolith::fbdev`, with the
   `fbdev` feature added to the protolith dependency. *R08-AC-1, R08-AC-2.*
2. `src/backend/fb.rs` is deleted and `src/backend/mod.rs` no longer declares it. *R08-AC-3.*
3. No framebuffer: the same `stele: no framebuffer (/dev/fb0): <reason>` message and exit status 1 as today.
   *R08-AC-4.*

## Gate

- **R08-AC-1** — On a fake 32 bpp framebuffer, `--render-fb fixtures/basic.html` writes the `--dump-png` render's pixels as BGRX rows padded to the stride. *Verify:* `cargo test --locked --jobs 2 --test render_fb -- --test-threads=2` exits 0.
- **R08-AC-2** — On a fake 16 bpp framebuffer it writes the same pixels as RGB565, and a surface larger than the screen is clipped to it. *Verify:* `cargo test --locked --jobs 2 --test render_fb -- --test-threads=2` exits 0.
- **R08-AC-3** — `src/backend/fb.rs` does not exist and nothing in `src/` names `backend::fb`. *Verify:* `test ! -e src/backend/fb.rs && ! grep -rn 'backend::fb\|mod fb' src` exits 0.
- **R08-AC-4** — With no framebuffer, `--headless --render-fb` prints a `stele: no framebuffer` line on stderr and exits 1. *Verify:* `cargo test --locked --jobs 2 --test render_fb -- --test-threads=2` exits 0.
- **R08-AC-5** — Every other test and golden passes; the i486 build and `accept` pass and the A2 delta is recorded. *Verify:* the `m0-acceptance` run on the PR's head commit, recorded in the PR.

## Risks

- **Frozen test lines.** `fb.rs`'s 21 in-module tests go with it; as issue #131 sets, the PR names each
  removed test with the protolith test that covers the same behaviour, for the owner's approval on the node PR.
  R04, whose only file was `fb.rs`, is retired with it: its entry and node spec are removed and git history
  keeps them.
- protolith converts from `0x00RRGGBB` or RGBA; Stele's `MemSurface` is RGBA with straight alpha, opaque after
  painting. The bytes on the device must match today's, which the test checks against the PNG render.
- Size: a small saving or none (one framebuffer path instead of two), measured from CI's A2 line.
