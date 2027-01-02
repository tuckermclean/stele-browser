# H02 — form-submission

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | D01, D03, F01 | F06, G01, H01, H04, R10 | S |

**Owns:** `src/form.rs`

## Purpose

Imported from the code. `form` turns a `<form>` element of a parsed `Dom` into the outbound
`fetch::Request` its submission sends, by HTML 4.01 §17.13.2's "successful controls". It is pure: no
I/O, no change to the DOM, and no panic on any input. The tty shell (H04) calls it when a submit control
or a text field is activated.

- **`serialize_submit(dom, form_id, base, activator)`** is `serialize_submit_with_overrides` with no
  overrides. **`serialize_submit_with_overrides(..., overrides)`** takes `(NodeId, String)` pairs that
  replace the `value` attribute of a text-like `<input>` (what the user typed in the shell).
- The form's descendants are walked in document order, at most `dom_util::DEPTH_CAP` deep; the walk does
  not descend into a control. A control contributes only when it has a `name` attribute and is not
  `disabled`:
  - `<input>`: `reset` and `button` never; `checkbox` and `radio` only when `checked`, with `value` or
    `on`; `submit` and `image` only when they are the `activator`, with `value` or the empty string
    (`image` sends no click coordinates); `file` sends its `value` attribute, the file name only; every
    other type sends the override or its `value` attribute (empty when absent). The type is read
    case-insensitively, `text` when absent.
  - `<textarea>`: its text content.
  - `<select>`: a plain select sends its first `selected` option, or else its first option; a
    `multiple` select sends one pair per selected option and none when none is selected. An option's
    value is its `value` attribute, or else its text.
  - `<button>`: only `type=submit` (the default) and only when it is the `activator`, with `value`.
- Names and values are encoded as `application/x-www-form-urlencoded`: a space becomes `+`,
  `A-Z a-z 0-9 - _ .` pass through, every other byte of the UTF-8 is `%XX` in upper-case hex; pairs are
  joined with `&`.
- The action is the form's `action` resolved against `base`, or `base` itself when it is missing or
  empty. `method` is `post` (any case) or else GET. GET replaces the action's query with the encoded
  pairs, and drops the `?` when there are none; POST keeps the action URL, sends the pairs as the body
  and adds `Content-Type: application/x-www-form-urlencoded`.
- A `form_id` or `activator` that names no node, a form with no controls and deeply nested markup all
  give a well-formed `Request`.

## Tests

`tests/form_submit.rs` (27 tests: GET and POST, excluded controls, checkboxes, radios, selects and
multi-selects, textarea, image and submit buttons, `<button>`, encoding of names and values, the action's
query, missing action and method, reset and button inputs, file inputs, hostile nesting, out-of-range
ids). The overrides are exercised through the tty shell in `browser::tests` of `src/browser.rs` (H04).

## Changes

none: imported

## Gate

- **H02-AC-1** — A GET form appends `?name=value&...` to its resolved action. *Verify:* `cargo test --locked --jobs 2 --test form_submit -- --exact --test-threads=2 get_form_with_two_text_inputs_appends_query_to_action` exits 0.
- **H02-AC-2** — A POST form sends the encoded pairs as the body with `Content-Type: application/x-www-form-urlencoded` and adds no query to its resolved action. *Verify:* `cargo test --locked --jobs 2 --test form_submit -- --exact --test-threads=2 post_form_sends_urlencoded_body_with_content_type_header` exits 0.
- **H02-AC-3** — Unnamed, disabled and unchecked controls contribute nothing; a checked checkbox sends its `value` or `on`; of a radio group only the checked member is sent. *Verify:* `cargo test --locked --jobs 2 --test form_submit -- --exact --test-threads=2 unnamed_disabled_and_unchecked_controls_are_excluded checkbox_only_submits_when_checked checkbox_with_no_value_attr_defaults_to_on radio_group_only_checked_member_submits` exits 0.
- **H02-AC-4** — A plain select sends its selected option, or its first option when none is selected, at most one pair, with the option's text when it has no `value`. *Verify:* `cargo test --locked --jobs 2 --test form_submit -- --exact --test-threads=2 select_contributes_selected_option_value select_with_no_selected_option_defaults_to_first select_option_with_no_value_attr_falls_back_to_its_text single_select_still_contributes_at_most_one_pair_after_multi_select_fix` exits 0.
- **H02-AC-5** — A `multiple` select sends one pair per selected option, and none when none is selected. *Verify:* `cargo test --locked --jobs 2 --test form_submit -- --exact --test-threads=2 multi_select_contributes_one_pair_per_selected_option multi_select_with_nothing_selected_contributes_nothing` exits 0.
- **H02-AC-6** — A textarea sends its text content. *Verify:* `cargo test --locked --jobs 2 --test form_submit -- --exact --test-threads=2 textarea_contributes_its_text_content` exits 0.
- **H02-AC-7** — A submit input, an image input and a `<button>` are sent only when they are the activator, an image input as a plain `name=value`; reset and button inputs are never sent. *Verify:* `cargo test --locked --jobs 2 --test form_submit -- --exact --test-threads=2 submit_button_included_only_when_it_is_the_activator image_submit_contributes_plain_name_value_not_fake_coordinates button_element_included_only_when_it_is_the_activator reset_and_button_type_inputs_never_submit` exits 0.
- **H02-AC-8** — A file input sends only its file name, urlencoded, with its `.` left unescaped. *Verify:* `cargo test --locked --jobs 2 --test form_submit -- --exact --test-threads=2 file_input_contributes_filename_only_no_multipart` exits 0.
- **H02-AC-9** — Names and values are encoded with `+` for a space and `%XX` for reserved and non-ASCII bytes. *Verify:* `cargo test --locked --jobs 2 --test form_submit -- --exact --test-threads=2 percent_encoding_of_spaces_reserved_and_unicode percent_encoding_of_name_too` exits 0.
- **H02-AC-10** — A GET replaces the action's own query, and a form with nothing to send submits to the bare action without a `?`. *Verify:* `cargo test --locked --jobs 2 --test form_submit -- --exact --test-threads=2 empty_form_submits_to_bare_action_with_no_query form_with_no_controls_at_all_but_existing_action_query_strips_it_on_get get_with_existing_action_query_and_named_controls_replaces_not_appends` exits 0.
- **H02-AC-11** — A missing action submits to the base URL, and a missing method is GET. *Verify:* `cargo test --locked --jobs 2 --test form_submit -- --exact --test-threads=2 missing_action_submits_to_base_itself missing_method_defaults_to_get` exits 0.
- **H02-AC-12** — Deeply nested controls and out-of-range form and activator ids give a request, not a panic. *Verify:* `cargo test --locked --jobs 2 --test form_submit -- --exact --test-threads=2 hostile_deeply_nested_controls_never_panics out_of_range_form_id_and_activator_never_panic` exits 0.
- **H02-AC-13** — An override is sent as the value of a text input that has no `value` attribute. *Verify:* `cargo test --locked --jobs 2 --lib -- --exact --test-threads=2 browser::tests::enter_in_a_filled_text_field_submits_the_owning_form_with_the_typed_value` exits 0.
- **H02-AC-14** — `method` is matched case-insensitively, the input `type` too, the encoding leaves `-` and `_` unescaped, an override wins over a `value` attribute the input has, a POST keeps a query its action already has, and the walk stops at `dom_util::DEPTH_CAP`. *Verify:* unpinned (no test uses an upper-case method or type, a `-` or `_` in a sent name or value, an override on an input with a `value` attribute, or a POST action with a query; the hostile-nesting test still passes without the cap, on the 16 MiB test-thread stack).

## Risks

- Real file upload (multipart) and image-button click coordinates are not supported; both are documented
  v0 simplifications.
- The walk does not look inside a control, and it does not handle controls outside the form that name it
  with a `form` attribute (HTML 4.01 has none).
- Issue #131 moves the form controls' interaction state to Protolith's widgets and keeps this module, the
  HTML 4.01 submission rules, Stele's own.
