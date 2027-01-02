# F06 — https-reuse

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| fetch | F04, G01, H02, R11 | none | M |

**Owns:** `tests/fetch_https_reuse.rs`

## Purpose

On a 486, fetch a page and four assets with one OpenSSL child and one
verified TLS connection when the server allows persistence. See D76.
F04 describes the imported client. This node supersedes its per-request
close rule for eligible requests and its separate capability probe
(F04-AC-14 and the corresponding parts of F04-AC-17).

## Tests

Use a loopback TLS fixture with a local CA and a counting wrapper. Include
a stub that rejects a required verification option. Pin the replacement
failure test before retiring the old help-output assertion. Keep the
existing trusted, wrong-host, wrong-IP, untrusted and EOF cases.

## Changes

Keep at most one idle child per client. Only serial, bodyless HTTPS GETs
with ordinary client-generated headers can reuse it. Match scheme, host
and effective port exactly. Recompute cookies and redirect policy at every
hop. Retire the child on a different origin, incompatible request, error,
timeout or drop. Retain close semantics on plain HTTP and submissions.
Never pipeline. Reject control characters in the request target and headers.

Only reuse after a complete HTTP/1.1 response with a single valid length
or fully consumed chunking including trailers. Reject ambiguous framing.
Honor all Connection fields and close tokens. Discard HTTP/1.0, upgrades
and EOF-delimited streams after reading the response. Keep existing limits.
Retry a stale reused socket at most once on a fresh verified connection,
only before response bytes for an eligible GET. Never replay a submission.

## Gate

- **F06-AC-1** — Five same-origin GETs launch one child and complete one TLS handshake. *Verify:* use the request, process and handshake counters in the TLS fixture.
- **F06-AC-2** — Test length, chunks with trailers, EOF, close, changed origin, malformed framing, stale sockets, retry limits and POST isolation. *Verify:* run `cargo test --locked --jobs 2 --test fetch_https_reuse -- --test-threads=2`.
- **F06-AC-3** — Verify required flags on every invocation. Missing support, invalid chains and identity mismatches fail closed. *Verify:* run the F04 library and fetch_https integration tests plus the new fixture.
- **F06-AC-4** — *Verify:* run the graph gate and record stripped and gzip i486 deltas against the merged base and verify gzip at most 1,474,560 bytes. Repeat the off-machine Hacker News replay at 16, 32, 40, 48 and 64 MiB on the emulated DX2/66, reporting failures separately.

## Risks

An unread byte can corrupt the next response. Prefer discarding a connection
when its boundary is uncertain. Revisit if supported OpenSSL versions accept
unknown verification options silently or idle-child memory hurts small guests.
