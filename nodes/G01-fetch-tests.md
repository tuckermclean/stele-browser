# G01 — fetch-tests

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | F01, F02, F03, F04, H02, D01, D02, G04 | F06, H06, H08 | M |

**Owns:** `tests/fetch_file.rs`, `tests/fetch_http1.rs`, `tests/fetch_https.rs`, `tests/fetch_url.rs`, `tests/form_submit.rs`, `tests/support/`

## Purpose

Imported from the code. The integration tests of the fetch layer and of form submission, against the
library's public API, and the in-process servers they talk to. None of them touches the external network.

- **`tests/support/mod.rs`** is shared test scaffolding, not a test file: an HTTP/1.1 fixture server bound to
  `127.0.0.1:0` on a background thread (routes for a Content-Length body, a chunked body, redirect chains,
  `Set-Cookie`/`Cookie` round trips and a POST echo; `spawn_raw` serves fixed bytes), and a TLS responder
  built on the system `openssl s_server` with a test CA it generates (`tls_certs_with`,
  `spawn_tls_responder`). `fetch_http1.rs` and `fetch_https.rs` include it with `mod support`.
- **`tests/fetch_url.rs`**: `Url` parsing (scheme, host, port, path, query; the scheme lowercased, the
  host's case kept) and relative-reference resolution (directory-relative, absolute-path, network-path,
  query-only and `..` references, fragments dropped, `file://` references against arbitrary directories).
- **`tests/fetch_file.rs`**: `file://` fetches of `fixtures/basic.html` (G04) and scratch files: the
  content type by extension, a missing file as a fetch error, a non-`file` scheme as unsupported, and
  `file_path` extraction.
- **`tests/fetch_http1.rs`**: the HTTP/1.1 client against the fixture server: GET with Content-Length and
  chunked bodies, `fixtures/basic.html` served through the server, POST bodies and content types,
  redirects (301, 303 and 307 method rules, the five-hop limit), an `https` URL dispatched rather than
  refused, malformed and truncated responses without a panic, and cookies over a real hop.
- **`tests/fetch_https.rs`**: delegated TLS against the `openssl s_server` responder: a trusted fetch, an
  untrusted CA and a host name mismatch refused with a legible error, a close-delimited response and a body
  line starting with `Q`; and, on a bare `CookieJar` with no responder and no request, a `Secure` cookie
  withheld from an `http` URL.
- **`tests/form_submit.rs`**: `form::serialize_submit` over a parsed `Dom` (HTML 4.01 §17.13.2): GET and
  POST, which controls submit (unnamed, disabled, unchecked, reset and button controls do not; the
  activating submit button does), select and multi-select, textarea, file inputs (file name only),
  percent-encoding, the action's existing query, and hostile input without a panic.

## Tests

The files above are the tests: `fetch_url.rs` (20), `fetch_file.rs` (8), `fetch_http1.rs` (17),
`fetch_https.rs` (6) and `form_submit.rs` (27). The criteria of F01–F04 and H02 cite many of them;
this node's criteria pin the harness's own claims, each checked by breaking the behaviour in a scratch edit.

## Changes

none: imported

## Gate

- **G01-AC-1** — `tests/fetch_url.rs` checks that a parsed URL's scheme is lowercased. *Verify:* `cargo test --locked --jobs 2 --test fetch_url -- --exact --test-threads=2 scheme_is_lowercased` exits 0.
- **G01-AC-2** — `tests/fetch_file.rs` checks that a `file://` fetch of a `.txt` file reports `text/plain`. *Verify:* `cargo test --locked --jobs 2 --test fetch_file -- --exact --test-threads=2 content_type_by_extension_txt` exits 0.
- **G01-AC-3** — Through the `tests/support/` fixture server, a chain of exactly five redirects is followed to the end and a longer chain fails as too many redirects. *Verify:* `cargo test --locked --jobs 2 --test fetch_http1 -- --exact --test-threads=2 redirect_chain_exceeding_max_five_is_too_many_redirects redirect_at_exactly_five_still_succeeds` exits 0.
- **G01-AC-4** — A `CookieJar` that took `sid=abc; Secure` from an `https` URL returns that cookie for the `https` URL and no `Cookie` header for the same host over `http`. *Verify:* `cargo test --locked --jobs 2 --test fetch_https -- --exact --test-threads=2 secure_cookie_set_over_https_is_not_sent_over_http` exits 0.
- **G01-AC-5** — `tests/form_submit.rs` checks that a checkbox submits only when it is checked. *Verify:* `cargo test --locked --jobs 2 --test form_submit -- --exact --test-threads=2 checkbox_only_submits_when_checked` exits 0.
- **G01-AC-6** — Every test in the five files passes. *Verify:* `cargo test --locked --jobs 2 --test fetch_url --test fetch_file --test fetch_http1 --test fetch_https --test form_submit -- --test-threads=2` exits 0.

## Risks

- `fetch_https.rs` needs a system `openssl` with `s_server`; without one the certificate generation
  asserts and the file fails. CI's runners have it.
- The fixture servers bind `127.0.0.1` on an ephemeral port and run on background threads; a machine that
  forbids loopback sockets fails these tests, not the code.
- G01-AC-6 is as strong as the tests it runs; the scratch checks broke only the behaviours named in
  G01-AC-1 to G01-AC-5.
