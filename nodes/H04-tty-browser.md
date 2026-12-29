# H04 — tty-browser

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | D01, D03, F01, S02, S07, L01, R01, R02, H02 | H01, H05, H07, R11 | M |

**Owns:** `src/browser.rs`

## Purpose

Imported from the code. `browser` is the pure core of the interactive terminal shell: a laid-out page with
its focusable regions, the view over it, the keyboard and mouse decoders, the key and mouse actions, the
history and the frame render. It has no terminal I/O; the read and draw loop is `run_browser` in
`src/main.rs` (H05), and the X11 shell there uses its `History`.

- **`Page::build(dom, styles, fragments, cols, url)`** renders the fragments to a full-height tty grid
  (R02) and extracts the **focusables** in paint order: one per run of interactive fragments carrying an
  equal `Interactive` (same href, or same control kind, name and form action), with fragments that carry
  none skipped over, so a wrapped link is one Tab stop. Each has a bounding cell rect (`rect_cells`, used for hit tests) and one cell span per
  fragment (`cell_spans`, used for the highlight). A separate DOM walk, mirroring the box tree's rules
  (`display: none` subtrees dropped, hidden inputs skipped, `<form>` sets the enclosing form, image
  maps counted), recovers the `NodeId` of each form control and its form; it zips the two lists and
  stops at the first kind mismatch, leaving later controls unresolved rather than wrongly matched.
  **`hit_test(col, row)`** returns the first focusable whose rect holds the cell.
- **`ViewState`** holds the scroll row, the focus, the size (content rows, the status line excluded),
  one edit buffer per text field touched, and the cursor (a character index). **`initial`** focuses the
  first focusable visible in the first screen, else the first one, and seeds a text field's buffer from
  its `value` attribute.
- **`KeyParser::feed`** turns raw bytes into `InputEvent`s and keeps an incomplete escape sequence for
  the next call: arrows, PageUp/PageDown (`ESC[5~`, `ESC[6~`), Shift-Tab (`ESC[Z`), F5 (`ESC[15~`), Tab,
  Enter (CR or LF), Backspace (DEL or BS), Ctrl-C, printable ASCII, and xterm SGR mouse reports
  (`ESC[<b;x;y` then `M` or `m`; press, release, wheel and motion; 1-based coordinates made 0-based).
  Unknown bytes are dropped, an unknown CSI drops `ESC[` and reparses the rest, and an SGR report still
  unterminated after 64 bytes of body is dropped.
- **gpm**: `GpmConnect::to_bytes` writes the 16-byte little-endian connect record; `parse_gpm_event`
  reads a 28-byte event record (`None` when shorter); `gpm_event_to_mouse` maps it to a `MouseEvent`
  (wheel first, then left, right, middle for down and up, motion for move and drag), `None` for a
  coordinate below 1 or a down or up with no button.
- **`apply_key(key, view, page)`** returns the next view and a `Command` (`None`, `Navigate`,
  `Submit`, `Back`, `Reload`, `Quit`). Up and Down scroll one row, PageUp and PageDown one screen, all
  clamped to the page. Tab and Shift-Tab cycle the focus, wrapping, and scroll the new focus into view.
  Enter on a link navigates to its href resolved against the page URL; on a submit or image control it
  submits the owning form (H02) with that control as the activator and every text buffer as an
  override; on an image map it follows the first area with an href. Backspace is `Back`, F5 and `r`
  `Reload`, `q` and Ctrl-C `Quit`. While a text field is focused, characters (`q` and `r` too) are typed
  into its buffer at the cursor (at most 4,096 characters), Backspace deletes before the cursor, Left
  and Right move it within the buffer, and Enter submits the owning form with no activator.
- **`apply_mouse`**: the wheel scrolls 3 rows; a left press in the content rows hit-tests at the scroll
  offset, focuses the hit and acts as Enter on it; a click on a text field only focuses it; every other
  event, a miss and the status-line row do nothing.
- **`History`**: `navigate` pushes and clears the forward list; `back` and `forward` move one entry and
  report whether they moved; `can_go_back` and `can_go_forward`.
- **`render_frame(page, view)`** returns the visible rows as ANSI text, the focused focusable's cell spans
  in black on yellow, each text field that has a buffer (one focused at least once) drawn over its cells when its first row is in the window (scrolled to keep the cursor
  in view, the cursor cell's colours swapped when focused), and a status line of the page URL and a key
  hint, cut or padded to the width. **`clamp_scroll`** pulls the scroll back into range after a resize.

## Tests

The inline module `browser::tests` in `src/browser.rs` (64 tests: focusable extraction, hit tests,
wrapped links, scrolling, Tab order, Enter on links and submit controls, history, key parsing, SGR mouse
parsing, frame render and highlight, the status line, empty and huge pages, stale focus, the gpm records,
mouse actions, text input editing and submission, `clamp_scroll`).

## Changes

none: imported

## Gate

- **H04-AC-1** — `Page::build` extracts links and form controls in document order with their href, kind and name. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::extracts_two_links_and_a_form_control_in_document_order` exits 0.
- **H04-AC-2** — `hit_test` returns the focusable under a cell and `None` elsewhere. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::hit_test_finds_the_right_focusable_and_none_outside_any` exits 0.
- **H04-AC-3** — A link wrapped over two lines is one focusable whose bounding rect covers both lines and which has one cell span per line; a one-line link has one span equal to its rect. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::a_wrapped_link_gets_one_cell_span_per_line_not_a_merged_full_width_box browser::tests::a_single_line_link_has_exactly_one_cell_span_equal_to_its_rect` exits 0.
- **H04-AC-4** — Repeated Down stops at the bottom, PageDown at the bottom stays there, and Up and PageUp at the top stay at 0. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::down_and_page_down_clamp_at_max_scroll browser::tests::up_and_page_up_clamp_at_zero` exits 0.
- **H04-AC-5** — Tab cycles the focus forward and wraps, Shift-Tab from no focus goes to the last and then backwards, and a newly focused off-screen focusable is scrolled into view. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::tab_cycles_focusables_in_order_and_wraps browser::tests::shift_tab_reverses_and_wraps_from_none_to_the_last browser::tests::tab_onto_an_offscreen_focusable_scrolls_to_reveal_it` exits 0.
- **H04-AC-6** — Enter on a link navigates to its href resolved against the page URL; Enter on a submit control returns the form's GET request with the activator's pair. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::enter_on_a_link_navigates_to_the_resolved_href browser::tests::enter_on_a_submit_control_builds_the_serialized_request` exits 0.
- **H04-AC-7** — `History` goes back and forward one entry at a time, refuses to go past either end, and a navigate clears the forward list. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::navigate_then_back_returns_the_prior_url browser::tests::back_at_the_first_entry_is_a_no_op browser::tests::can_go_back_false_at_the_first_entry_true_after_navigate_false_again_after_back browser::tests::back_and_forward_interplay_and_bounds` exits 0.
- **H04-AC-8** — `KeyParser` decodes the arrows, PageUp, PageDown, Shift-Tab, F5, Tab, Enter (CR and LF), Backspace (DEL and BS), Ctrl-C and plain characters. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::parses_arrow_keys browser::tests::parses_page_up_down_and_shift_tab_and_f5 browser::tests::parses_tab_enter_backspace_and_plain_chars` exits 0.
- **H04-AC-9** — An escape sequence split over several feeds is kept and resolved, a lone ESC stays buffered, garbage never yields a special key, and an unknown CSI falls back to its last byte as a character. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::a_partial_escape_sequence_split_across_two_feeds_still_resolves browser::tests::a_partial_tilde_sequence_split_byte_by_byte_still_resolves browser::tests::a_lone_escape_with_nothing_following_stays_buffered_not_a_panic browser::tests::garbage_bytes_never_panic_and_do_not_falsely_report_special_keys browser::tests::unknown_csi_sequence_falls_back_to_the_trailing_byte_as_plain_char` exits 0.
- **H04-AC-10** — SGR mouse reports decode to left and right presses, a release and wheel up and down at 0-based cells, also when split over two feeds; a malformed report, or an unterminated one 200 digits long, yields no mouse event. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::parses_sgr_mouse_left_press browser::tests::parses_sgr_mouse_wheel_up browser::tests::parses_sgr_mouse_wheel_down browser::tests::parses_sgr_mouse_right_press browser::tests::parses_sgr_mouse_release browser::tests::malformed_sgr_mouse_sequence_is_dropped_not_panicking browser::tests::a_partial_sgr_mouse_sequence_split_across_two_feeds_still_resolves browser::tests::an_unterminated_sgr_mouse_sequence_past_the_length_cap_is_dropped_not_panicking` exits 0.
- **H04-AC-11** — `render_frame` shows `rows` content lines plus the status line and marks the focused focusable with the highlight background, which an unfocused frame does not carry; highlighting a wrapped link's cell spans marks the cells of each of its lines and none of the rest of its bounding box; the status line carries the page URL. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::frame_render_windows_the_viewport_at_the_scroll_offset browser::tests::frame_render_highlights_the_focused_cells_differently_from_unfocused browser::tests::frame_render_highlights_only_a_wrapped_links_actual_cells_not_its_bounding_box browser::tests::frame_render_status_line_carries_the_url` exits 0.
- **H04-AC-12** — A page with no focusables, a page with over 1,000 of them and a stale focus index do not panic, and Tab and Enter are no-ops where there is nothing to act on. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::empty_page_tab_and_enter_are_no_ops_scroll_stays_bounded browser::tests::a_huge_synthetic_page_does_not_panic_on_extraction_or_scroll browser::tests::stale_focus_index_past_the_end_of_focusables_does_not_panic` exits 0.
- **H04-AC-13** — The gpm connect record is the exact 16 bytes; an event record is parsed field by field, a short one is skipped, a wheel record maps to wheel up or down, and a down with no button or a coordinate below 1 maps to no event. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::gpm_connect_serializes_to_the_exact_16_byte_record browser::tests::gpm_event_parses_a_hand_built_left_down_record browser::tests::gpm_event_wheel_record_maps_to_wheel_up_and_down browser::tests::gpm_event_too_short_record_is_skipped_not_panicking browser::tests::gpm_event_with_no_button_and_no_wheel_maps_to_no_mouse_event_on_a_down_type browser::tests::gpm_event_zero_or_negative_coordinates_never_underflow_panic` exits 0.
- **H04-AC-14** — The wheel scrolls `WHEEL_SCROLL_LINES` rows per notch and clamps; a left click on a link focuses it and navigates, on a submit control (at a scroll offset) submits; a click on empty space, on the status-line row or off the grid, and every other mouse event, do nothing. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::apply_mouse_wheel_scrolls_a_few_lines_and_clamps browser::tests::apply_mouse_click_on_a_link_focuses_and_navigates browser::tests::apply_mouse_click_on_a_submit_control_builds_the_request_accounting_for_scroll_offset browser::tests::apply_mouse_click_on_empty_space_is_a_no_op browser::tests::apply_mouse_click_on_the_status_line_row_is_ignored browser::tests::apply_mouse_off_grid_coordinates_never_panic browser::tests::apply_mouse_right_and_middle_press_and_release_and_move_are_no_ops` exits 0.
- **H04-AC-15** — `is_text_input_kind` is true for text-like input types and false for submit, button, reset, checkbox, radio, hidden, image and file. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::is_text_input_kind_truth_table` exits 0.
- **H04-AC-16** — In a focused text field, characters (`q` and `r` too) are appended to its buffer, Backspace deletes the last character and is not `Back`, and Left and Right move the cursor within the buffer; on a focused link `q`, `r` and Backspace still quit, reload and go back. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::typing_into_a_focused_text_input_appends_to_its_buffer_and_advances_the_cursor browser::tests::backspace_in_edit_mode_deletes_from_the_buffer_and_is_not_command_back browser::tests::q_and_r_type_into_a_focused_text_input_instead_of_quitting_or_reloading browser::tests::q_r_and_backspace_on_a_focused_link_still_quit_reload_and_go_back browser::tests::left_and_right_move_the_cursor_and_clamp_at_the_buffer_bounds` exits 0.
- **H04-AC-17** — Enter in a text field submits the owning form with the typed values of every field, also after Tab has moved from one field to the next; a click on a text field focuses it without submitting. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::enter_in_a_filled_text_field_submits_the_owning_form_with_the_typed_value browser::tests::multi_field_form_persists_buffers_across_tab_and_submits_both browser::tests::enter_on_a_focused_text_input_now_submits_its_form_instead_of_a_no_op browser::tests::clicking_a_text_input_focuses_it_without_submitting` exits 0.
- **H04-AC-18** — `clamp_scroll` pulls an out-of-range scroll back to the new maximum and leaves an in-range one alone. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::clamp_scroll_pulls_an_out_of_range_offset_back_to_the_new_max browser::tests::clamp_scroll_leaves_an_in_range_offset_unchanged` exits 0.
- **H04-AC-19** — The 4,096-character buffer cap; seeding a buffer from the `value` attribute only the first time a field is focused, so a buffer survives Tab away and back; `render_frame` highlighting the cell spans rather than the bounding box; the status-line row being skipped before the hit test; Enter on an image map; the field drawing and its cursor marker; the exact key hint; the DOM walk stopping at the first kind mismatch; Up, Down, PageUp and PageDown moving the scroll by one row or one screen; the wheel step of 3 rows; the black-on-yellow highlight colours; `select` and `textarea` not being text-input kinds; inserting and deleting at a cursor inside the buffer; the 64-byte SGR cap itself. *Verify:* unpinned (no test fails when one of these changes: the scroll tests check only the clamps, the wheel and highlight tests compare against the constants themselves, the editing tests type and delete only at the end of the buffer, an unterminated report yields no event with or without the cap, the wrapped-link test highlights the spans itself, and a status-row click finds nothing under it either way).

## Risks

- Two different links with the same href merge into one focusable when no other focusable comes between
  them, even with plain text between them (a documented v0 approximation); the merged rect then covers
  that text, so a click on it follows the link.
- The NodeId recovery depends on mirroring `layout::box_tree`'s tagging rules by hand; when the box tree
  changes them, later form controls lose their `NodeId` and Enter on them does nothing.
- Issue #131 moves the form controls' interaction state to Protolith's widgets (`TextField`, `Toggle`,
  `Button`, `List`); that would replace the text-field editing here.
