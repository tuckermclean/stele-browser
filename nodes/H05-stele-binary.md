# H05 — stele-binary

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | H01, H03, H04, D01, D02, F01, S03, S05, S06, S07, S08, T02, I01, I02, I03, L01, L05, R01, R02, R03, R04, R05, R06 | G02, G04, G05, G06, G07, H06, H07, H08, R07, R08, R09, R10 | L |

**Owns:** `src/main.rs`

## Purpose

Imported from the code. `src/main.rs` is the `stele` binary: it parses the command line and drives the
library's pipeline (fetch, parse, author sheets, cascade, box tree, layout, then a backend) for each mode.

- **Modes.** No argument prints `HELLO_LINE` (H01; acceptance A4), and so does a command line naming no
  mode. `--x11 <src>` runs the X11 shell and exits 1 with a message when it cannot connect.
  `--headless` with `--dump-text <src>` prints the tty render (`--cols N`, default 80; a frameset goes
  through `frames::render`, H03); with `--dump-png <src> <out.png>` writes a PNG; with
  `--render-fb <src>` paints `/dev/fb0` (exit 1 when it cannot); with `--audit-contrast <src>` prints
  each text fragment whose repaired contrast is under the minimum and exits 1, or prints `0 violations`;
  with none of these it prints a usage line. A bare `<src>` runs the X11 shell when `$DISPLAY` or
  `$WAYLAND_DISPLAY` is set and not blank (falling back to the terminal shell when the connection fails),
  or the terminal shell; `--tty` forces the terminal shell.
- **`parse_args`** never fails: unknown flags are ignored, a flag missing its value or with a bad number
  leaves the default, and the first non-flag word is the source. `--dump-png` takes its two positionals
  with `--chrome`, `--viewport-height N` and `--scroll-to ID` anywhere among them. When the second
  positional is missing it leaves `--dump-png` unset, and the words after it are read as ordinary
  arguments (`--dump-png --chrome page.html` sets `--chrome` and makes `page.html` the source).
  `--color-scheme` reads `dark`, else `light`, and records that it was given; only then is the scheme
  stamped as `data-theme` and `data-mode` on the root element. The scheme drives `prefers-color-scheme`
  in `--dump-text`, `--dump-png` and `--audit-contrast`; `--render-fb`, `--stats`, the X11 shell and the
  terminal shell always use light. `--stats` and `--no-bg-images` are switches.
- **`resolve_url`** keeps `http`, `https`, `file` and `about` URLs and turns anything else into an
  absolute `file://` URL against the working directory. **`normalize_address_input`** (the X11 address
  bar) prefixes `http://` to a bare host and keeps schemed, `about:`, `data:` and path input.
- **`--dump-text`** renders at `cols × 8` px wide; a fetch failure prints an empty line.
- **`--dump-png`** renders 800 px wide, as tall as the content (at most 20,000 px), or
  `--viewport-height` px (clamped to 1-20,000) laid out as a viewport, scrolled so `--scroll-to`'s element is at the top
  (`position: fixed` boxes stay put); `--no-bg-images` skips CSS background images. A fetch failure or a
  frameset writes a blank 1×1 PNG; a write failure prints an error. `--chrome` composes the page into an
  800×600 window under the browser chrome (R05) with the final URL in the address bar.
- **`--render-fb`** reads the framebuffer geometry from sysfs, renders at its width and writes the
  converted pixels (R04) to the device; without the geometry it renders at 1,024 px and then fails.
- **`--stats`**, read only with `--dump-text` and `--dump-png`, prints to stderr, before the render, `stele --stats: N ignored declaration(s), N ignored
  at-rule(s), N media block(s), N missing glyph(s)`: the counts summed over the document's `<style>`
  sheets (S07; linked sheets are not counted), and the characters T02 cannot map counted over the
  laid-out text; stdout is unchanged.
- **The X11 shell (`run_x11`)** opens a 1,024×768 window (R06) with a server-side back buffer, draws
  the chrome and the document band under it, and loops: drain events, classify each
  (`classify_x11_intent`), coalesce, act. Arrows scroll 60 px, PageUp and PageDown a window height, the
  wheel 60 px; F5 and the reload button reload; `q`, Escape and Ctrl-Q quit; the back and forward
  buttons walk `History` (H04); the attestations button opens `about:attestations`; a click on a
  document link navigates; a click on the address field focuses it, after which keys edit it
  (Enter commits through `normalize_address_input`, Escape or a click elsewhere cancels) and do not
  scroll, reload or quit, except Ctrl-Q. A resize re-lays out the page from the kept DOM; an Expose
  re-presents the back buffer and, the first time, takes the keyboard focus. A load failure shows
  `Failed to load: …` in the status bar and keeps the previous page. `STELE_X11_STATS` prints loop
  counters on quit.
- **The terminal shell (`run_browser`)** puts stdin in raw mode, enables xterm SGR mouse reports when no
  gpm daemon answers at `/dev/gpmctl`, and loops: poll stdin and gpm every 250 ms, decode events (H04),
  apply them, and act on the command: navigate, submit (a fetched POST or GET, recorded in the history
  under its final URL), back, reload, quit. A terminal resize reloads the page at the new width. A load
  failure shows a `Could not load` page. The terminal is restored on exit.

## Tests

The inline module `tests` in `src/main.rs` (123 tests, run with `--bin stele`: `parse_args`, the
display detection, `resolve_url` and `normalize_address_input`, the X11 helpers and
`classify_x11_intent`, `--dump-text` against `goldens/basic.tty.txt` and `goldens/link-css.tty.txt`,
the colour scheme, `--dump-png` against `goldens/basic.png`, viewport height and `--scroll-to`, background
images, `--render-fb` into temporary files, `--stats`, `--audit-contrast`) and `tests/stats_cli.rs`
(3 tests running the built binary with `--stats`). `accept.sh` runs the binary too: A3's tty goldens
(`--tty-only`, in the gate), A4's hello and A5z's timing on the i486 binary, and A5u's `--chrome`
screenshot (`gate.known_red` outside CI, `SPEC.md` D4).

## Changes

none: imported

## Gate

- **H05-AC-1** — `parse_args` reads `--headless`, `--dump-text` and `--cols`, defaults to 80 columns, ignores unknown flags, and leaves the defaults for a trailing flag without its value or a non-numeric `--cols`. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::parse_args_defaults_when_empty tests::parse_args_reads_headless_dump_text_and_cols tests::parse_args_defaults_cols_to_80_when_not_given tests::parse_args_ignores_unrecognized_flags_rather_than_failing tests::parse_args_trailing_flag_with_missing_value_does_not_panic tests::parse_args_non_numeric_cols_falls_back_to_default` exits 0.
- **H05-AC-2** — `--dump-png` takes its source and output path with `--chrome` before, between or after them and `--viewport-height` before or after them, and leaves `--dump-png` unset when the output path is missing. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::parse_args_reads_dump_png_source_and_out_path tests::parse_args_dump_png_missing_out_path_does_not_panic_or_partially_set tests::parse_args_dump_png_no_chrome_leaves_chrome_false tests::parse_args_dump_png_chrome_before_src_sets_chrome_and_positionals tests::parse_args_dump_png_chrome_between_src_and_out_sets_chrome_and_positionals tests::parse_args_dump_png_chrome_after_out_sets_chrome_and_positionals tests::parse_args_dump_png_viewport_height_before_src_sets_flag_and_positionals tests::parse_args_dump_png_chrome_and_viewport_height_before_src_sets_both_and_positionals tests::parse_args_dump_png_viewport_height_after_out_still_sets_flag_and_positionals tests::parse_args_dump_png_no_viewport_height_leaves_it_none` exits 0.
- **H05-AC-3** — `parse_args` reads `--tty`, `--viewport-height`, `--scroll-to`, `--no-bg-images`, `--render-fb`, `--stats` and `--audit-contrast`; all but `--scroll-to` are off by default; and a missing or bad value of `--viewport-height`, `--render-fb` or `--audit-contrast` sets nothing. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::parse_args_reads_tty_flag tests::parse_args_tty_defaults_to_false_when_absent tests::parse_args_reads_viewport_height tests::parse_args_viewport_height_defaults_to_none_when_absent tests::parse_args_viewport_height_missing_or_non_numeric_value_is_a_no_op_not_a_panic tests::parse_args_reads_scroll_to tests::parse_args_scroll_to_after_the_dump_png_positionals_still_parses tests::parse_args_recognizes_no_bg_images_flag tests::parse_args_no_bg_images_defaults_to_false tests::parse_args_reads_render_fb_source tests::parse_args_render_fb_missing_value_does_not_panic_or_partially_set tests::parse_args_reads_stats_flag tests::parse_args_stats_defaults_to_false tests::parse_args_recognizes_audit_contrast tests::parse_args_audit_contrast_with_no_trailing_value_is_a_no_op_not_a_panic` exits 0.
- **H05-AC-4** — `--color-scheme` reads `dark` and `light`, makes `auto` and a bad value light, and records whether the flag was given. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::parse_args_reads_color_scheme_dark tests::parse_args_reads_color_scheme_light tests::parse_args_color_scheme_auto_resolves_to_light tests::parse_args_color_scheme_defaults_to_light_and_not_given_when_absent tests::parse_args_color_scheme_bad_value_falls_back_to_light_not_a_panic tests::parse_args_color_scheme_trailing_flag_with_missing_value_does_not_panic` exits 0.
- **H05-AC-5** — A graphical display is available when `DISPLAY` or `WAYLAND_DISPLAY` is set to a non-blank value. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::graphical_display_available_false_when_neither_var_is_set tests::graphical_display_available_false_when_both_are_empty_strings tests::graphical_display_available_true_when_display_is_set tests::graphical_display_available_true_when_only_wayland_display_is_set tests::graphical_display_available_false_when_whitespace_only` exits 0.
- **H05-AC-6** — `resolve_url` keeps `http`, `https`, `file` and `about` URLs and makes a bare path a `file://` URL whose path is absolute; `normalize_address_input` prefixes `http://` to a trimmed bare host and keeps schemed and path input. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::resolve_url_passes_through_https_scheme tests::resolve_url_passes_through_http_and_file_schemes tests::resolve_url_passes_through_about_scheme tests::resolve_url_turns_a_bare_relative_path_into_an_absolute_file_url tests::resolve_url_turns_a_bare_absolute_path_into_a_file_url tests::normalize_address_input_prepends_http_to_a_bare_host tests::normalize_address_input_passes_through_schemed_and_path_input tests::resolve_url_used_by_edit_commit_never_panics_on_typed_address_bar_shapes` exits 0.
- **H05-AC-7** — `--dump-text` of `fixtures/basic.html` and `fixtures/link-css.html` matches `goldens/basic.tty.txt` and `goldens/link-css.tty.txt`, applies the linked sheet in source order, clips to a narrower `--cols`, and renders an empty string for a missing file or an unsupported scheme. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::dump_text_over_file_fetch_matches_the_tty_golden tests::dump_text_over_file_fetch_matches_the_link_css_golden tests::link_css_hidden_paragraph_is_actually_removed_by_the_external_sheet tests::link_css_later_style_block_wins_the_source_order_tie_over_the_earlier_link tests::narrower_cols_clip_wide_lines_more_than_default tests::dump_text_on_a_missing_file_is_a_clean_empty_string_not_a_panic tests::dump_text_on_an_unsupported_scheme_is_a_clean_empty_string` exits 0.
- **H05-AC-8** — `stamp_color_scheme` sets `data-theme` and `data-mode` on the root; in the `--dump-text` render, dark with the stamp makes attribute selectors and `prefers-color-scheme` both follow it, dark without the stamp changes only the media query, and light without the stamp is the golden render; in the `--dump-png` render, dark changes the pixels, stamped or not, light without the stamp is the golden PNG, and `write_dump_png_opts` writes the dark render to disk unchanged. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::stamp_color_scheme_sets_data_theme_and_data_mode_on_the_root_element tests::stamp_color_scheme_is_total_on_the_trivial_default_dom tests::stamped_color_scheme_attribute_makes_an_attribute_selector_match_end_to_end tests::color_scheme_default_does_not_stamp_and_matches_the_pre_t1b_golden_path tests::color_scheme_dark_flag_toggles_visible_text_via_stamped_attribute_and_media_query tests::color_scheme_dark_without_stamping_only_affects_media_queries_not_attribute_selectors tests::dump_png_color_scheme_default_matches_the_pre_t1d_render tests::dump_png_color_scheme_dark_stamped_changes_the_rendered_pixels tests::dump_png_color_scheme_dark_without_stamping_still_reads_media_queries tests::write_dump_png_opts_threads_color_scheme_through_to_disk` exits 0.
- **H05-AC-9** — `--dump-png` writes an 800 px wide PNG (`fixtures/basic.html` byte-identical to `goldens/basic.png`), exactly `--viewport-height` tall when given, resolves images against the final URL and applies a linked sheet. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::dump_png_over_file_fetch_produces_a_valid_png_at_the_default_width tests::dump_png_color_scheme_default_matches_the_pre_t1d_render tests::dump_png_with_viewport_height_clamps_the_encoded_png_to_the_requested_height tests::dump_png_resolves_relative_img_src_against_the_post_redirect_final_url tests::dump_png_applies_an_external_link_stylesheet` exits 0.
- **H05-AC-10** — `--scroll-to` with `--viewport-height` puts the element at the top while a fixed box stays put; without a viewport height it renders like no `--scroll-to`; an unknown id renders without failing (on the test page, whose first 200 px hold only the fixed box, it gives the same PNG as `--viewport-height` alone). *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::scroll_to_composes_the_target_at_top_with_a_fixed_marker_unmoved tests::scroll_to_without_viewport_height_is_a_no_op tests::scroll_to_unknown_id_degrades_to_an_unscrolled_viewport_render` exits 0.
- **H05-AC-11** — Background images are painted by default and left out with `--no-bg-images`. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::dump_png_default_paints_background_images tests::no_bg_images_flag_produces_a_distinct_image_free_render` exits 0.
- **H05-AC-12** — A missing file, an unsupported scheme or a frameset gives the blank 1×1 PNG; the PNG is written to disk, and an unwritable path is an error. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::dump_png_on_a_missing_file_is_a_clean_blank_png_not_a_panic tests::dump_png_on_an_unsupported_scheme_is_a_clean_blank_png tests::dump_png_on_a_frameset_document_is_a_clean_blank_png tests::blank_png_is_a_valid_1x1_png tests::write_dump_png_writes_valid_png_bytes_to_disk tests::write_dump_png_to_an_unwritable_path_is_a_clean_err_not_a_panic` exits 0.
- **H05-AC-13** — The `--render-fb` surface is the requested width, and a missing file is an error; with a sysfs geometry and a writable device, height × stride bytes are written; with neither it is an error. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::render_fb_surface_paints_a_real_document_at_the_requested_width tests::render_fb_surface_on_a_missing_file_is_a_clean_err_not_a_panic tests::render_fb_to_with_real_tmp_geometry_and_a_writable_tmp_device_succeeds tests::render_fb_to_with_guaranteed_absent_sysfs_and_device_is_a_clean_err_not_a_panic` exits 0.
- **H05-AC-14** — `--stats` sums the sheets' ignored declarations, ignored at-rules and media blocks, counts the missing glyphs of the text fragments, and formats the line with correct plurals. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::aggregate_stats_is_all_zero_for_no_sheets tests::aggregate_stats_sums_across_multiple_sheets tests::format_stats_line_matches_the_documented_shape tests::format_stats_line_pluralizes_singular_and_plural_correctly tests::stats_pipeline_end_to_end_aggregates_a_real_documents_author_css tests::stats_pipeline_is_all_zero_for_a_document_with_no_author_css tests::count_missing_glyphs_is_zero_for_an_empty_fragment_slice tests::count_missing_glyphs_counts_across_multiple_text_fragments tests::count_missing_glyphs_ignores_box_and_image_fragments tests::stats_pipeline_reports_missing_glyphs_for_a_real_document` exits 0.
- **H05-AC-15** — The binary with `--stats` prints the line to stderr and an unchanged stdout, all zeros for a page without author CSS, and counts missing glyphs. *Verify:* `cargo test --locked --jobs 2 --test stats_cli -- --exact --test-threads=2 stats_flag_prints_the_aggregated_line_to_stderr_and_leaves_stdout_unchanged stats_flag_with_no_author_css_prints_all_zeros stats_flag_counts_missing_glyphs_for_unmappable_characters` exits 0.
- **H05-AC-16** — `--audit-contrast` finds no violation on the clean, kitchen-sink and presentational fixtures or a background-image-only box; a fetch failure is an error and a frameset has no violations. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::audit_contrast_reports_zero_violations_on_a_clean_black_on_white_fixture tests::audit_contrast_reports_zero_violations_on_the_kitchen_sink_fixture tests::audit_contrast_reports_zero_violations_on_the_presentational_fixture tests::audit_contrast_reports_zero_violations_on_a_background_image_only_box tests::audit_contrast_on_a_fetch_failure_is_a_clean_err_not_a_panic tests::audit_contrast_on_a_frameset_document_is_empty_not_an_error` exits 0.
- **H05-AC-17** — The X11 helpers: a re-layout from a kept DOM gives fragments and a height; a painted band is viewport-sized whatever the document's height; rows cropped past the content are white; the retained-rows scroll plan copies and repaints the right strips and is a full repaint for a jump of a window or more. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::reflow_from_dom_renders_without_fetching tests::reflow_from_dom_returns_state_without_a_document_surface tests::paint_viewport_band_allocates_a_viewport_sized_surface_not_the_document tests::full_scroll_of_a_tall_document_only_ever_paints_viewport_bands tests::crop_surface_rows_pads_below_content_with_white_not_black tests::scroll_blit_scrolling_down_copies_up_and_paints_the_bottom_strip tests::scroll_blit_scrolling_up_copies_down_and_paints_the_top_strip tests::scroll_blit_jump_at_or_past_win_h_is_full tests::scroll_blit_no_op_scroll_paints_nothing tests::scroll_blit_small_window_and_small_delta_stay_bounded` exits 0.
- **H05-AC-18** — Unfocused, `q` and Escape quit, the arrows and pages scroll and F5 reloads; with the address field focused, keys become edit operations (`q` inserts, Escape cancels, Enter commits) and scrolling keys, the wheel and F5 do nothing; Shift selects the second keysym column; Ctrl-Q always quits; the edit argument is the buffer and cursor only while focused. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --exact --test-threads=2 tests::classify_x11_intent_unfocused_matches_pre_packet_behavior_exactly tests::classify_x11_intent_focused_routes_to_edit_and_q_no_longer_quits tests::classify_x11_intent_shift_column_reaches_through_to_edit_insert tests::classify_x11_intent_wheel_scroll_is_gated_on_address_focus tests::classify_x11_intent_ctrl_q_quits_focused_or_unfocused tests::x11_edit_arg_is_none_when_unfocused_and_some_when_focused` exits 0.
- **H05-AC-19** — With no argument, or no recognized mode, the binary prints `HELLO_LINE`. *Verify:* `cargo test --locked --jobs 2 --test session_cache -- --exact --test-threads=2 h05_ac19_no_argument_prints_hello_line h05_ac19_unrecognized_mode_prints_hello_line` exits 0 (pinned by H06).
- **H05-AC-20** — The mode dispatch other than `--headless --dump-text` (which `tests/stats_cli.rs` runs) and the exit codes (`--x11` exit 1, `--render-fb` exit 1, `--audit-contrast`'s violation lines and exit 1, the usage line), `--stats` counting zero on a fetch failure, `resolve_url` joining a relative path to the working directory, an unknown `--scroll-to` id rendering unscrolled, `--scroll-to` being unset by default and after a missing value, `--dump-text` and `--dump-png` stamping the scheme only when the flag is given, `--render-fb` refusing a frameset, a missing file or an unsupported scheme on its own (without the check, the `render_fb` tests still get an error, from the missing framebuffer geometry, on a machine without `/dev/fb0`), the X11 auto-detect fallback, the `--chrome` composition, the `run_x11` and `run_browser` loops, terminal restore and the gpm connection. *Verify:* an explicit `--x11` that cannot reach an X server exits 1 with its error line, and the X11 auto-detect fallback prints its notice: `cargo test --locked --jobs 2 --test session_cache -- --exact --test-threads=2 r07_h05_ac20_explicit_x11_without_a_server_exits_1 r07_h05_ac20_auto_detect_falls_back_to_the_terminal_shell_with_a_notice` exits 0 (pinned by R07); `--render-fb`'s failure exit 1 with its `stele: no framebuffer (/dev/fb0):` line: `cargo test --locked --jobs 2 --test render_fb -- --exact --test-threads=2 r08_h05_ac20_render_fb_failure_exits_1_with_no_framebuffer_line` exits 0 (pinned by R08). The rest is unpinned (no test fails when one of these changes; no CI test drives an X server, a tty or a gpm daemon; `--chrome` is pinned only by A5u, which fails outside CI's checkout path, `SPEC.md` D4).

## Risks

- `scroll_blit` and `ScrollBlit` are dead code kept with their tests; every X11 scroll is a full redraw.
- A resize in `--x11` re-runs `reflow_from_dom`, which re-fetches every linked style sheet, every `<img>`
  and every background image (issue #121 names only the sheets and the background images), and animated
  GIFs show only frame 0 (issue #119).
- In the terminal shell a terminal resize, back and reload re-fetch the page, a submitted POST is reloaded
  as a GET of its final URL, and a frameset is laid out as an ordinary document.
- `--dump-text` of a frameset resolves the frames against the requested URL, not the final one after a
  redirect.
- Issue #131 replaces the X11 and framebuffer backends and the chrome with Protolith's and makes the
  backend choice degrade from X11 to framebuffer to console, which changes the mode dispatch here.
- The file is over 4,600 lines; a change to one mode rebuilds and retests the whole binary.
