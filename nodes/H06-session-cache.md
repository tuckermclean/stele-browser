# H06 — session-cache

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| shell | H01, H05, S08, I03, G01 | H08, R07 | M |

**Owns:** `src/session.rs`, `tests/session_cache.rs`
**Resolves:** #121

## Purpose

In `--x11`, a window resize runs `reflow_from_dom` (H05, `src/main.rs`), which re-fetches every external
stylesheet (`stele::stylesheets::collect_all_author_sheets`, S08) and every CSS background image
(`stele::bg_images::collect_bg_images`, I03). `fetch` has no cache, and HTTPS execs `openssl` each time. A test
on 2026-11-25 measured 2 extra requests per resize on a page with one stylesheet and one background tile,
although `reflow_from_dom`'s doc comment promises a zero-network guarantee. This node keeps what the load
fetched in the session and reflows a resize from it.

The session moves into the library (`src/session.rs`, `pub mod session` in H01's `src/lib.rs`), so a test in
`tests/` can load a page and resize it. H08 (animated GIFs) builds its frame ticks on the same session, so the
cache is built once, here.

## Tests

- `tests/session_cache.rs` (new): serves a page with one external stylesheet and one CSS background image from
  a local HTTP server that counts requests (`tests/support/`, G01; a counting helper goes there if it lacks
  one), loads it through the session, resizes it several times, and compares request counts and fragments.
- Red target: `cargo test --locked --jobs 2 --test session_cache -- --test-threads=2`.

## Changes

1. `src/session.rs`: a session that loads a URL once (fetch, parse, the author sheets and the background
   images, each fetched once) and reflows at a given width from what it holds. Media queries are width
   dependent, so the fetched sheets are kept before they are flattened for a width, and a resize re-flattens
   them without fetching. *H06-AC-1, H06-AC-2, H06-AC-3.*
2. `run_x11` in `src/main.rs` uses the session for the load and for every resize. *H06-AC-4.*

## Gate

- **H06-AC-1** — Loading the page makes exactly one request for the document, one for the stylesheet and one for the background image, and N resizes after it make no request. *Verify:* `cargo test --locked --jobs 2 --test session_cache -- --test-threads=2` exits 0.
- **H06-AC-2** — A resize to width W gives the same fragments as a fresh load at width W, including a stylesheet `@media` rule that applies only above a width. *Verify:* `cargo test --locked --jobs 2 --test session_cache -- --test-threads=2` exits 0.
- **H06-AC-3** — A stylesheet or background image whose fetch failed at load stays absent after a resize and is not fetched again. *Verify:* `cargo test --locked --jobs 2 --test session_cache -- --test-threads=2` exits 0.
- **H06-AC-4** — Neither `reflow_from_dom` nor the resize arm of `run_x11` in `src/main.rs` calls `collect_all_author_sheets` or `collect_bg_images`: a resize reflows through the session. *Verify:* `cargo test --locked --jobs 2 --bin stele -- --test-threads=2` exits 0, and the reviewer reads both in the PR's diff.
- **H06-AC-5** — Every golden and every other test passes unchanged. *Verify:* the gate passes in CI on the PR's head commit.

## Risks

- `src/main.rs`'s in-module tests call `reflow_from_dom(&dom, &url, width)` (`reflow_from_dom_renders_without_fetching`
  and `reflow_from_dom_returns_state_without_a_document_surface`). An implementer never edits a `#[cfg(test)]`
  block: keep that function's signature (it may delegate to the session), or name the exact test lines that
  must change in the PR for the owner's approval.
- Retained sheets and decoded background images cost memory for the page's life; they were already held after
  each reflow, so the peak does not grow.
- Size: a small delta on `stele-i486` (a struct and a cache), measured from CI's A2 line.
