# H08 — x11-gif-animation

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| shell | G01, H01, H05, H06, H07, I01, I02, L01, L04, R02, R03, R07, R10 | none | L |

**Owns:** `src/anim.rs`, `tests/gif_animation.rs`, `fixtures/anim-*`
**Resolves:** #119

## Purpose

Charter K2 requires animated GIFs ("non-negotiable, it is 1996"). `src/img/gif.rs` (I01) decodes and composites
every frame, disposal methods included, but nothing plays them back: `--x11` shows frame 0. This node plays them
in the `--x11` window, built once on protolith's X11 (R07, H07) and on the session cache of H06, as the owner
ordered (the plan's Q1). `--dump-png`, `--dump-text` and `--render-fb` keep showing frame 0, and the goldens do
not change. The framebuffer shell stays as it is.

The frame budget is the owner's decision `DECISIONS.md` D76 (the plan's Q6): retained frames stay palette-indexed under a
2 MiB budget, so a 468x60 30-frame banner fits in about 0.85 MB on a 16 MB machine; a GIF over the budget shows
frame 0 and does not animate.

## Tests

- `tests/gif_animation.rs` (new), against `src/anim.rs` (`pub mod anim` in H01's `src/lib.rs`) and H06's session:
  the clock rules, the budget, and a page with an animated GIF served by a counting local server
  (`tests/support/`), ticked and resized.
- `fixtures/anim-*` (new): at least one small animated GIF made for the test (for example `fixtures/anim-loop.gif`,
  with a loop count and mixed delays) and a page that shows it (`fixtures/anim-page.html`).
- Red target: `cargo test --locked --jobs 2 --test gif_animation -- --test-threads=2`.

## Changes

1. Retained frames: frame 0 stored once as the RGBA image the page already uses, the other frames kept
   palette-indexed (indices plus palette) and shared by `Rc`; their total retained bytes across the page are
   at most 2 MiB (`MAX_ANIM_EXTRA_BYTES` or its successor), else the image is still. *H08-AC-1.*
2. `FragmentKind::Image` (L01) holds an `Rc<RgbaImage>`, so a tick swaps a pointer and copies no frame; the
   painter (R03), the tty grid (R02) and block layout (L04) follow. *H08-AC-2.*
3. `src/anim.rs`: the clock. A delay of 10 ms or less plays as 100 ms; the NETSCAPE2.0 loop count is honoured
   and playback stops on the last frame; a large elapsed time (after a suspend) is reduced modulo the loop
   length; the next-due time is the earliest frame due among the visible animations. *H08-AC-3, H08-AC-4.*
4. A tick changes only the pixels of the animated image's rectangle: no fetch, no decode, no re-layout, and a
   repaint of only that rectangle's rows when it is in the viewport; an off-screen GIF does not tick.
   Expanding a palette-indexed frame to RGBA for the painter is a palette lookup, not a decode. *H08-AC-5,
   H08-AC-6.*
5. `run_x11`'s event loop waits for events with a timeout of the time left until the next frame is due, and
   with no timeout when nothing animates. *H08-AC-7.*

## Gate

- **H08-AC-1** — An animated GIF whose non-first frames fit the 2 MiB palette-indexed budget animates; one over it shows frame 0 and does not animate; frame 0 is stored once. *Verify:* `cargo test --locked --jobs 2 --test gif_animation -- --test-threads=2` exits 0.
- **H08-AC-2** — A tick replaces the image fragment's `Rc` with the next frame's, and the fragment list is otherwise identical (same rectangles, same order). *Verify:* `cargo test --locked --jobs 2 --test gif_animation -- --test-threads=2` exits 0.
- **H08-AC-3** — A frame delay of 0 or 10 ms advances after 100 ms; 20 ms advances after 20 ms; a GIF with loop count N stops on its last frame after N loops; an elapsed time of many loops lands on the frame the remainder selects. *Verify:* `cargo test --locked --jobs 2 --test gif_animation -- --test-threads=2` exits 0.
- **H08-AC-4** — The next-due time is the smallest remaining delay among visible animations, and none when no visible GIF animates. *Verify:* `cargo test --locked --jobs 2 --test gif_animation -- --test-threads=2` exits 0.
- **H08-AC-5** — Over 20 ticks and 3 resizes after the load, the local server sees no request, and no layout runs on a tick. *Verify:* `cargo test --locked --jobs 2 --test gif_animation -- --test-threads=2` exits 0.
- **H08-AC-6** — A tick's repaint covers only the rows of the changed image's rectangle within the viewport, and changes pixels only inside that rectangle; a GIF scrolled out of view repaints nothing. *Verify:* `cargo test --locked --jobs 2 --test gif_animation -- --test-threads=2` exits 0.
- **H08-AC-7** — With an animation running, `run_x11` sleeps until the next frame is due rather than polling on a fixed interval; with none, it blocks on events. *Verify:* the reviewer reads the loop's wait in the PR's diff, and the `x11-smoke` job's log on the PR's head commit is recorded in the PR.
- **H08-AC-8** — `--dump-png`, `--dump-text` and `--render-fb` show frame 0, and every golden is unchanged. *Verify:* the gate passes in CI on the PR's head commit, with `git diff --stat origin/main -- goldens` empty.
- **H08-AC-9** — The PR changes exactly the five frozen in-module test lines named under Risks and no other `#[cfg(test)]` line, each approved by the owner on the PR. *Verify:* the reviewer compares the PR's diff of `#[cfg(test)]` blocks with the list, and the owner's approval is linked in the PR.

## Risks

- **Frozen test lines (the owner approves them on the node PR, the plan's Q6).** Holding `Rc<RgbaImage>` in
  `FragmentKind::Image` changes five existing in-module test lines, each by adding `.into()` (or the
  equivalent `Rc::new`), at main's commit when this plan was written:
  `src/backend/raster.rs` lines 1058 (`kind: FragmentKind::Image { image }`), 1077
  (`kind: FragmentKind::Image { image: RgbaImage::new(2, 2) }`) and 1122
  (`kind: FragmentKind::Image { image: RgbaImage::new(1, 1) }`); `src/backend/tty.rs` line 1011
  (`kind: FragmentKind::Image { image: RgbaImage::new(1, 1) }`); and `src/main.rs` line 4556
  (`kind: layout::FragmentKind::Image { image: RgbaImage::new(1, 1) }`). The lines may have moved by then;
  the PR names them as they are.
- The palette-indexed store adds about 60–100 lines to `src/img/gif.rs` (I01), measured on A2. A GIF whose
  frames use local colour tables keeps a palette per frame.
- CPU on a 486: a tick must stay a strip repaint; culling text runs outside the repainted rows in
  `raster::paint_at` keeps the strip cheap on long pages, and benefits scrolling too.
- Size: a comparable earlier attempt cost about +4 KB on `stele-i486`; the node reports its measured delta
  from CI's A2 line against the floppy's headroom.
