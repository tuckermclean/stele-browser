# R06 — x11-client

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | L01 | H05, R07 | L |

**Owns:** `src/backend/x11.rs`

## Purpose

Imported from the code. `stele::backend::x11` is a hand-written X11 client over `UnixStream`, enough to open a
window on a bitmap-only kdrive/Xfbdev server, put the painted pixels into it and read the keyboard and mouse
(`--x11`). It uses no X library, no new crate (only `rustix`, already a dependency, for `poll`) and no
`unsafe`. The pure half encodes and decodes the wire protocol and is unit-tested; `XConnection` drives it over
a socket and is checked by hand only. All fields are little-endian (the client sends byte order `l`).

- **Connecting.** `parse_display` reads `$DISPLAY` as `[host]:display[.screen]` (screen 0 by default; `unix` or
  an empty host means local); no `:` or a non-numeric display number is an error. `parse_xauthority` reads an
  `.Xauthority` buffer and returns the `MIT-MAGIC-COOKIE-1` cookie of the matching display number, else the
  first one, else `None`; a record cut short ends the parse with `None`, even when an earlier record would have
  been the fallback (a matching record before it is still returned). `encode_setup_request` sends protocol 11.0
  with the auth name and data, each padded to 4 bytes. `parse_setup_reply` reads the resource-id base and mask,
  the maximum request length, the pixmap formats, the keycode range and the first screen's root, visual and
  depth; a failed reply is an error with the server's reason, an Authenticate reply is an error, and a
  truncated one is an error, never a panic. `IdAllocator` hands out `base | (counter & mask)`.
- **Requests.** `encode_create_window` (back pixel and event mask, `WINDOW_EVENT_MASK` = KeyPress,
  ButtonPress, Exposure, StructureNotify), `encode_map_window`, `encode_set_input_focus` (revert to parent,
  current time; sent only once the window is viewable), `encode_create_gc` (graphics exposures off),
  `encode_create_pixmap`, `encode_free_pixmap`, `encode_copy_area` (the scroll primitive),
  `encode_get_keyboard_mapping` and `encode_put_image` (ZPixmap, data padded to 4 bytes).
  `put_image_requests` splits an image into bands of whole rows so that no request exceeds the server's
  maximum request length, offsets every band by `dst_y_base`, sends nothing for a zero stride or height, and
  makes progress (one row per band) even under a tiny limit.
- **Input.** `parse_keyboard_mapping_reply` returns the keysyms per keycode and the flat keysym list;
  `keysym_for_keycode` indexes it by `(keycode - min_keycode) * per + column`, falling back to column 0 when
  the column is out of range. `keysym_to_key` maps printable ASCII (`0x20..=0x7e`) to `Char` and the named
  keys (Enter, Backspace, Tab, Escape, the arrows, Page Up/Down, F5, Home, End, Delete) to `X11Key`.
  `parse_event` decodes KeyPress, ButtonPress, Expose and ConfigureNotify from a 32-byte packet, masking off
  the SendEvent bit; any other code is `Other`, and a short buffer is `None`. `describe_x_error` names an
  error packet's code and request.
- **Coalescing.** `coalesce` folds a batch of `XIntent`s: adjacent `ScrollBy`s add up (saturating), adjacent
  `Expose`s merge into their bounding box, only the last `Resize` survives, and clicks, reload, quit and edits
  pass through in order.
- **Hit-testing.** `hit_test_pixel(fragments, x, y)` returns the `href` of the last fragment in paint order
  whose `Link` rect contains the point (half-open), or whose `ImageMap` resolves an area with an `href` at
  the point, scaled from the image's natural size to its rendered rect (L01's `hit_test_scaled`). A `nohref`
  area contributes nothing.
- **`XConnection`.** Connects to `/tmp/.X11-unix/X<n>` (local displays only) with the cookie from `$XAUTHORITY`
  or `~/.Xauthority` if any, and offers the requests above. `read_reply` queues the events that arrive before a
  reply and prints error packets to stderr. `begin_frame`/`end_frame` batch requests into one write.
  `drain_events` blocks for one event, then takes every queued one and every event already readable on the
  socket (`rustix::event::poll` with a zero timeout).

## Tests

The inline module `backend::x11::tests` in `src/backend/x11.rs` (68 tests: `DISPLAY` and `.Xauthority`
parsing, the setup request and reply, the id allocator, every request encoder, `PutImage` banding, the keyboard
mapping, keysyms, events, error decoding, `read_reply` over an in-memory stream, coalescing, hit-testing). No
X server runs in CI; `XConnection` is checked by hand.

## Changes

none: imported

## Gate

- **R06-AC-1** — `parse_display` treats `unix:0.0` as a local display. *Verify:* superseded by R07-AC-4.
- **R06-AC-2** — `parse_xauthority` returns the cookie whose display number matches, not just the first. *Verify:* superseded by R07-AC-4.
- **R06-AC-3** — The setup request is byte order `l`, protocol 11.0, with the padded auth name and data, byte for byte. *Verify:* superseded by R07-AC-4.
- **R06-AC-4** — `parse_setup_reply` extracts every field it reads, and a failed reply is an error carrying the server's reason. *Verify:* superseded by R07-AC-4.
- **R06-AC-5** — `IdAllocator` keeps the counter within the mask. *Verify:* superseded by R07-AC-4.
- **R06-AC-6** — `CreateWindow`, `SetInputFocus`, `CreateGC` (graphics exposures off) and `CopyArea` are encoded byte for byte. *Verify:* superseded by R07-AC-4.
- **R06-AC-7** — `PutImage` pads its data to 4 bytes; `put_image_requests` keeps every band under the request limit and offsets every band by `dst_y_base`. *Verify:* superseded by R07-AC-4.
- **R06-AC-8** — The keyboard mapping reply's keysyms are read from byte 32 on, and a column beyond the mapping's width falls back to column 0. *Verify:* superseded by R07-AC-4.
- **R06-AC-9** — Printable ASCII keysyms, the space included, map to `Char`, and `0xff50`, `0xff57`, `0xffff` map to Home, End and Delete. *Verify:* superseded by R07-AC-4.
- **R06-AC-10** — `parse_event` masks off the SendEvent bit and reads ConfigureNotify's width and height. *Verify:* superseded by R07-AC-4.
- **R06-AC-11** — `describe_x_error` names a `BadMatch` on `CreateWindow`. *Verify:* superseded by R07-AC-4.
- **R06-AC-12** — `read_reply` queues the events that arrive before the reply. *Verify:* superseded by R07-AC-4.
- **R06-AC-13** — `coalesce` sums a run of scrolls, keeps only the last resize, and merges a run of exposes into their bounding box. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::x11::tests::coalesce_sums_a_wheel_storm_into_one_scroll backend::x11::tests::coalesce_keeps_only_the_last_resize backend::x11::tests::coalesce_unions_an_expose_series` exits 0.
- **R06-AC-14** — A link rect is half-open (its right and bottom edges miss), the last overlapping link in paint order wins, an image map area resolves after scaling from the natural to the rendered size, and a `nohref` area finds no link. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::x11::tests::hit_test_pixel_on_rect_edges backend::x11::tests::hit_test_pixel_overlapping_links_returns_the_topmost_paint_order backend::x11::tests::hit_test_pixel_resolves_image_map_area_with_natural_to_rendered_scaling backend::x11::tests::hit_test_pixel_image_map_nohref_area_does_not_navigate` exits 0.
- **R06-AC-15** — The other request encoders, the other `DISPLAY`, setup-reply and event cases, the tiny-limit and zero-size banding cases, the named-key table beyond Home, End and Delete, the order of clicks and quit in `coalesce`, a `nohref` area not overwriting an earlier match, and everything `XConnection` does over a real socket. *Verify:* superseded by R07-AC-4, except the order of clicks and quit in `coalesce` and a `nohref` area not overwriting an earlier match, which R07 keeps: `cargo test --locked --jobs 2 --test session_cache -- --exact --test-threads=2 r07_r06_ac15_nohref_area_does_not_overwrite_an_earlier_link_match r07_r06_ac15_coalesce_keeps_click_order_between_scroll_runs r07_r06_ac15_coalesce_keeps_quit_in_order_and_breaks_scroll_runs` exits 0 (pinned by R07).

## Risks

- `XConnection` is checked by hand only; a protocol mistake in the socket half shows up only against a real
  server.
- Big-endian servers, remote displays (TCP), and servers that ask for further authentication are not
  supported.
- `run_x11` must not send `SetInputFocus` before the first `Expose`, or a real server answers `BadMatch`.
- The owner has decided to move this client to Protolith's `x11` module (issue #131, which settles `SPEC.md`'s
  D1); this node maps the code as it is today.
- Issues #119 (animated GIFs) and #121 (re-fetch on resize) change the `--x11` loop in `src/main.rs`, which
  uses this module.
