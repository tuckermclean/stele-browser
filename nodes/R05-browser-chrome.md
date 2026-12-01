# R05 — browser-chrome

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | S02, T03, R01 | G06, H05, R09, R10 | M |

**Owns:** `src/backend/chrome.rs`, `src/backend/address_edit.rs`

## Purpose

Imported from the code. The chrome of the `--x11` window and of the `--chrome` screenshot mode:
`backend::chrome` lays out and paints the top bar and the status bar, and `backend::address_edit` is the
address field's edit buffer. Both are pure: no I/O and no event handling. `run_x11` in `src/main.rs` (the shell
area) owns the state, the clicks and the keys.

- **`chrome::layout(win_w, win_h)`** returns a `ChromeLayout` of pixel rects. The top bar is `TOP_H` (28) high
  and the status bar `STATUS_H` (18) high at the bottom, each full width; the viewport is the height between
  them. In a window shorter than 46px the top bar keeps up to 28px and the status bar gets what is left. In the
  top bar, from the left: `back` and `forward` (24px squares), `reload` (20px), then the `address` field, which
  takes the space up to `attest` (20px) and the `throbber` (20px) at the right, with 4px gaps and a 2px inset.
  Every size is clamped with saturating arithmetic, so no rect is wider or taller than the window and no window
  size panics; a `0x0` window gives zero-size rects, and in a narrow window the buttons overlap or run past the
  right edge.
- **`chrome::draw(surface, layout, state)`** paints both bars `#dddddd` and never touches the viewport.
  `back` and `forward` are `#c8c8c8` boxes with a dark `<`/`>`, dimmed (a lighter box and a gray glyph) when
  `can_go_back`/`can_go_forward` is false. `reload` shows `R` and `attest` shows `©`, always enabled. The
  address field is white with the URL in dark ink, or, while editing (`state.edit` is `Some((buffer,
  cursor))`), the live buffer and a 2px caret at the width of the buffer's first `cursor` characters
  (measured with T03's `Metrics`). The throbber is a centred dot when idle and, while loading, a tick at one
  of four positions (`throbber_frame % 4`). Every text draw is clipped to its field, and every sub-draw skips
  a zero-size rect. Text is 16px normal weight, centred with integer arithmetic so the host and i486 renders
  agree byte for byte.
- **`AddressEdit`** holds `buffer`, `cursor` (a character index, not a byte offset) and `focused`.
  `focus(seed)` loads the seed with the cursor at its end. `blur` only clears `focused`. `insert_char` inserts
  at the cursor and moves it on; control characters are refused, and nothing is inserted once the buffer holds
  `MAX_LEN` (2,048) characters. `backspace` removes the character before the cursor, `delete_forward` the one
  after it; `move_left`/`move_right` stop at the ends; `move_home`/`move_end` jump. `commit` returns the
  trimmed buffer and blurs, or returns `None` and leaves the focus alone when the trimmed buffer is empty.
  Every mutation first clamps a cursor that lies past the end.

## Tests

The inline modules `backend::chrome::tests` in `src/backend/chrome.rs` (26 tests: layout geometry and order,
tiny windows, bar colour, the viewport left untouched, clipping of long text, the caret, button dimming and
glyphs, degenerate windows) and `backend::address_edit::tests` in `src/backend/address_edit.rs` (21 tests:
focus, insert, delete, moves, commit, blur, control characters, the length cap, non-ASCII text, a hostile
cursor, a random-operation fuzz). `accept.sh`'s A5u compares a `--chrome` screenshot of `fixtures/basic.html`
with `goldens/chrome-basic.png`; it passes only at CI's checkout path (`SPEC.md` D4, `gate.known_red`).

## Changes

none: imported

## Gate

- **R05-AC-1** — The top bar sits at the top, the status bar at the bottom, and the viewport fills exactly the height between them, full width. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::chrome::tests::layout_normal_window_matches_the_spec_geometry backend::chrome::tests::layout_bars_and_viewport_never_overlap_for_a_normal_window` exits 0.
- **R05-AC-2** — The forward button does not overlap its neighbours, and the address field ends before the attestations button. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::chrome::tests::layout_forward_button_has_nonzero_size_and_does_not_overlap_siblings backend::chrome::tests::layout_attest_button_has_nonzero_size_and_does_not_overlap_siblings` exits 0.
- **R05-AC-3** — A tiny window lays out without panicking. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::chrome::tests::layout_tiny_window_never_panics_and_yields_non_negative_sizes` exits 0.
- **R05-AC-4** — The top bar is painted `#dddddd` and the viewport is left untouched. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::chrome::tests::draw_paints_the_top_bar_color_in_the_middle_of_the_top_bar backend::chrome::tests::draw_never_touches_the_viewport_region` exits 0.
- **R05-AC-5** — A very long URL, or a very long edit buffer, does not paint outside the address field. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::chrome::tests::draw_a_hostile_long_url_does_not_spill_outside_the_address_field backend::chrome::tests::draw_a_hostile_long_edit_buffer_does_not_spill_outside_the_address_field` exits 0.
- **R05-AC-6** — While editing, the field shows the live buffer and the caret at the measured width of the characters before the cursor. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::chrome::tests::draw_address_focused_shows_live_buffer_and_caret_at_expected_offset` exits 0.
- **R05-AC-7** — The forward button is dimmed when there is nowhere to go forward, and the reload button paints a glyph in its box. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::chrome::tests::draw_forward_button_dims_when_can_go_forward_is_false backend::chrome::tests::draw_paints_a_non_background_pixel_inside_the_reload_button` exits 0.
- **R05-AC-8** — `focus` loads the seed with the cursor at its end and sets `focused`. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::address_edit::tests::focus_seeds_buffer_cursor_at_end_and_sets_focused` exits 0.
- **R05-AC-9** — `insert_char` inserts at the cursor and moves it on, by character rather than byte, refuses control characters, and drops input past `MAX_LEN`. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::address_edit::tests::insert_char_at_start_middle_and_end backend::address_edit::tests::non_ascii_chars_round_trip_without_panicking_or_splitting_codepoints backend::address_edit::tests::insert_char_rejects_control_chars backend::address_edit::tests::insert_char_past_max_len_is_silently_dropped` exits 0.
- **R05-AC-10** — `backspace` at the end removes the last character and moves the cursor back; `delete_forward` at the start removes only the first character. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::address_edit::tests::backspace_at_end_removes_last_char_and_decrements_cursor backend::address_edit::tests::delete_forward_at_start_removes_first_char_cursor_unchanged` exits 0.
- **R05-AC-11** — `move_right` stops at the end of the buffer. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::address_edit::tests::move_right_clamps_at_end` exits 0.
- **R05-AC-12** — `commit` returns the trimmed buffer and blurs, and a whitespace-only buffer commits nothing and stays focused. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::address_edit::tests::commit_non_empty_returns_trimmed_and_blurs backend::address_edit::tests::commit_whitespace_only_buffer_returns_none_and_leaves_focused_unchanged` exits 0.
- **R05-AC-13** — `blur` clears `focused` and leaves the buffer and cursor as they were. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::address_edit::tests::blur_sets_focused_false_and_does_not_touch_buffer_or_cursor` exits 0.
- **R05-AC-14** — A cursor set past the end is clamped before the next edit, so the edit lands at the end and the cursor stays in bounds. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 backend::address_edit::tests::a_hostile_out_of_bounds_cursor_is_clamped_before_the_next_mutation_not_a_panic` exits 0.
- **R05-AC-15** — The bars are exactly 28 and 18 pixels high; the address field is white; the button sizes, gaps and inset, the colours other than the bar's, the `<`, `>` and `©` glyphs and the throbber's frames are as described; zero-size rects and degenerate windows draw without panicking. *Verify:* unpinned (the layout tests compare against the constants; the white fill is covered by the bar colour in the tests; the exact look is pinned only by A5u, which fails outside CI's checkout path).

## Risks

- The owner has decided to rebuild the chrome from Protolith's `ui` widgets (a `Button`, a `TextField` with
  `TextEdit` replacing `AddressEdit`), keeping Stele's layout and look (issue #131, which settles `SPEC.md`'s
  D1). This node maps the code as it is today.
- The address field does not scroll: a caret past the right edge is clipped away and not shown.
- The address field has no selection, and `blur` does not restore the URL; the caller paints `url` when not
  editing.
- `layout` does not check that the address field keeps a minimum width; in a narrow window it collapses to
  zero.
