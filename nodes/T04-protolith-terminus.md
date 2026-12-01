# T04 — protolith-terminus

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| text | B01, T01, T03, R07 | R09 | M |

**Owns:** none of its own: it changes only its deps' files.
**Resolves:** #131

## Purpose

The font step of the protolith migration (issue #131, the plan's Q2 (f)). Stele embeds a generated Terminus
4.49.1 subset (T01: `src/text/terminus_glyphs.rs`, 191 glyphs, ASCII and Latin-1, 12/16/20/24/32 px, normal and
bold, made by `tools/gen-terminus-glyphs.py` from `third_party/terminus-font/`), looked up through
`lookup(size_px, weight, ch)` with a hollow-box fallback, and measured by T03's `TerminusFont`. protolith ships
the same Terminus subset as `font-terminus-*` features (0x20–0x7E and 0xA0–0xFF, one feature per size and
weight) with `Terminus::glyph(ch)`, but has no 12 px bold.

Stele uses protolith's glyphs for every size and weight whose glyphs are byte-identical to its own, and keeps
its own table only for what protolith lacks (12 px bold), so every golden stays byte-identical. The missing 12 px
bold goes to protolith as an issue; when protolith has it, a later node moves that table too. `src/surface/`
stays Stele's (the plan's Q2): protolith's canvas is XRGB with no alpha, and Stele's RGBA surface with alpha
blending makes the PNG goldens.

## Tests

- No new test file. Before deleting a table, the node checks in its PR that protolith's glyph rows equal
  Stele's for every character of that size and weight (a one-off comparison, its output recorded). After it,
  `src/text/terminus_glyphs_tests.rs` (T01's hand-checked table tests) and every golden pass, the tests unchanged
  apart from the case below and the frozen lines in Risks.
- `src/text/terminus_glyphs_tests.rs` (T01) gains a case, `only_the_12px_bold_table_is_generated`: the text of
  `terminus_glyphs.rs` (`include_str!`) defines exactly two glyph tables (`const SIZE<n>_<weight>_<range>`, as
  T04-AC-4's pattern counts them; `const SIZES` is not one), `SIZE12_BOLD_ASCII` and `SIZE12_BOLD_LATIN1`. It
  fails before the change (20 tables).
- Red target: `cargo test --locked --jobs 2 --lib text -- --test-threads=2`.

## Changes

1. The protolith dependency gains the `font-terminus-*` features for 12, 16, 16-bold, 20, 20-bold, 24,
   24-bold, 32 and 32-bold. *T04-AC-1.*
2. `lookup` (and with it T03's metrics and R01's glyph drawing) reads those sizes from protolith; the hollow
   box and the transliteration fallback stay Stele's. *T04-AC-2, T04-AC-3.*
3. `src/text/terminus_glyphs.rs` and its generator keep only the 12 px bold table. The generator reads the
   Terminus 4.49.1 BDF files from outside the repository (`--bdf-dir`), as today. *T04-AC-4.*

## Gate

- **T04-AC-1** — The PR records the one-off comparison: for each of the nine moved size-and-weight tables, every one of the 191 characters has the same rows in protolith as in Stele's table. *Verify:* the comparison's output in the PR, reviewed against the commands it ran.
- **T04-AC-2** — T01's table tests and T03's metric tests pass unchanged. *Verify:* `cargo test --locked --jobs 2 --lib text -- --test-threads=2` exits 0.
- **T04-AC-3** — Every golden is byte-identical: A3 through A5x pass with no golden changed. *Verify:* `CARGO_BUILD_JOBS=2 ./accept.sh --tty-only` exits 0 apart from `gate.known_red`, and `git diff --stat origin/main -- goldens` is empty.
- **T04-AC-4** — `src/text/terminus_glyphs.rs` defines glyph rows only for 12 px bold (`SIZE12_BOLD_ASCII`, `SIZE12_BOLD_LATIN1`), and `tools/gen-terminus-glyphs.py` emits only that table. *Verify:* `test "$(grep -cE '^const SIZE[0-9]+_(NORMAL|BOLD)_(ASCII|LATIN1)' src/text/terminus_glyphs.rs)" = 2 && grep -q '^const SIZE12_BOLD_ASCII' src/text/terminus_glyphs.rs` exits 0, and the reviewer reads the generator's change.
- **T04-AC-5** — The i486 build and `accept` pass and the A2 delta is recorded. *Verify:* the `m0-acceptance` run on the PR's head commit, recorded in the PR.

## Risks

- **Frozen test lines.** `every_table_entry_is_present_and_non_degenerate` iterates
  `terminus_glyphs::TABLES` and checks 95 ASCII and 96 Latin-1 entries per size and weight
  (`src/text/terminus_glyphs_tests.rs:150-155`). If `TABLES` cannot keep that shape once only 12 px bold is
  Stele's, those lines change; the PR names each changed line for the owner's approval on the node PR (issue
  #131's rule).
- If any moved table differs from Stele's by one row, that size stays Stele's: the goldens are the contract, and
  the PR says which sizes moved.
- `third_party/terminus-font/` and the OFL attribution stay while Stele still generates a table from it; the
  `about:attestations` page names Terminus's OFL either way.
- Size: protolith stores glyphs as packed rows (`include_bytes!` of `.bin` files); the delta against Stele's
  generated tables is measured from CI's A2 line and may be a small saving.
