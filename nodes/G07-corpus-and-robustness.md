# G07 — corpus-and-robustness

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | D01, D02, S05, S06, S07, I01, I02, F01, F02, L01, L05, R01, R02, R03, B02, H05, G02, G04, G05 | none | M |

**Owns:** `tests/kitchen_sink_golden.rs`, `tests/fuzz_totality.rs`, `tests/stats_cli.rs`, `fixtures/kitchen-sink.html`, `fixtures/soup.html`, `fixtures/httpforever.html`, `fixtures/evidence/README.md`, `fixtures/evidence/httpforever.*`, `goldens/kitchen-sink.*`, `goldens/httpforever.*`

## Purpose

Imported from the code. The whole-pipeline coverage pages, the totality fuzz harness and the `--stats`
command-line test.

- **`fixtures/kitchen-sink.html`**, "the everything page": headings, inline markup, lists, blockquote,
  `pre`, `hr`, `br`, a table with `colspan`/`rowspan`, a form, plain and floated images, author flexbox,
  open and closed `<details>`, `<noscript>`, entities and an `@media` rule in one document.
  `tests/kitchen_sink_golden.rs` renders it through the library (fetching its images over `file://`) at 80
  columns against `goldens/kitchen-sink.tty.txt` and at 800 px against the pixels of
  `goldens/kitchen-sink.png`, and checks that its images decode, `<br>` breaks the line and the
  `<details>` states hold. `accept.sh` A5a and A5b compare the binary's dumps byte for byte, and A5z times
  its first paint against a 150 ms wall-clock budget, under `--tty-only` and in CI's `accept` job alike
  (the instruction-count method needs a QEMU plugin that CI's runner lacks, so there it is skipped with a
  note).
- **`fixtures/httpforever.html`**, a real-world page (httpforever.com) with its external style sheet inlined:
  the dark-theme fidelity fixture. `accept.sh` A3r and A3s compare its light and `--color-scheme dark`
  renders with `goldens/httpforever.light.png` and `httpforever.dark.png`. `fixtures/evidence/` keeps its
  sources (`httpforever.raw.html`, `httpforever.style.css`, both described as untouched copies) and a
  Chrome print-to-PDF capture of the live page (`httpforever.chrome-reference.pdf`). `fixtures/evidence/
  README.md` describes this evidence and the CSS1 float evidence (G05).
- **A3q**: `--audit-contrast` reports no contrast violation on `basic`, `images`, `kitchen-sink`,
  `presentational`, `table-border`, `table-spacing` and `httpforever` (G04, G02, G06, G05 and this node's
  fixtures), and on `httpforever.html` under `--color-scheme dark`.
- **`tests/fuzz_totality.rs`**: a seeded, hand-rolled mutation fuzzer (no `cargo-fuzz`). It drives byte
  mutations of 17 real HTML fixtures (G02, G04, G05 and this node's `kitchen-sink.html` and `soup.html`, a tag-soup
  page) and random blobs through parse, author sheets, cascade, box tree, layout, the tty render and,
  every tenth input, the raster painter and PNG encoder; random CSS strings through the CSS parser and a
  cascade over a one-paragraph document; and mutations of the image fixtures (G02), every fourth input a
  random blob instead, through the decoders. The pass condition is that nothing panics. Its fixed seeds make every run the same.
- **`tests/stats_cli.rs`** runs the real `stele` binary (`CARGO_BIN_EXE_stele`) on scratch documents:
  `--stats` prints its aggregated line to stderr and leaves stdout as it was, counts zero for a document
  without author CSS, and counts missing glyphs.

## Tests

`tests/kitchen_sink_golden.rs` (6 tests), `tests/fuzz_totality.rs` (11), `tests/stats_cli.rs` (3), and
`accept.sh --tty-only`'s A3q, A3r, A3s, A5a, A5b and A5z. D02, R02, R03, I01, L02, L05, S04, T02 and H05
cite several of them.

## Changes

none: imported

## Gate

- **G07-AC-1** — `fixtures/kitchen-sink.html` renders at 80 columns exactly as `goldens/kitchen-sink.tty.txt` and at 800 px to the pixels of `goldens/kitchen-sink.png`. *Verify:* `cargo test --locked --jobs 2 --test kitchen_sink_golden -- --exact --test-threads=2 kitchen_sink_tty_dump_matches_golden kitchen_sink_png_matches_golden_pixels` exits 0.
- **G07-AC-2** — The binary's text and PNG dumps of `fixtures/kitchen-sink.html`, and its light and dark PNG dumps of `fixtures/httpforever.html`, equal their goldens. *Verify:* `CARGO_BUILD_JOBS=2 ./accept.sh --tty-only` prints `PASS A5a`, `PASS A5b`, `PASS A3r` and `PASS A3s`.
- **G07-AC-3** — The 800 random byte blobs of the fixed seed, driven through parse, author sheets, cascade, box tree, layout and the tty render (and the raster painter and PNG encoder for every tenth), never panic. *Verify:* `cargo test --locked --jobs 2 --test fuzz_totality -- --exact --test-threads=2 fuzz_fully_random_blobs_never_panic` exits 0.
- **G07-AC-4** — With `--headless --dump-text`, `--stats` writes its line to stderr and leaves stdout byte-identical to a run without it. *Verify:* `cargo test --locked --jobs 2 --test stats_cli -- --exact --test-threads=2 stats_flag_prints_the_aggregated_line_to_stderr_and_leaves_stdout_unchanged` exits 0.
- **G07-AC-5** — Every test in the three test files passes. *Verify:* `cargo test --locked --jobs 2 --test kitchen_sink_golden --test fuzz_totality --test stats_cli -- --test-threads=2` exits 0.
- **G07-AC-6** — `--audit-contrast` finds no violation on the A3q corpus, in the light scheme and on `httpforever.html` in the dark one. *Verify:* unpinned (A3q passes it, but a scratch low-contrast paragraph, `color:#fafafa` on white, added to `fixtures/basic.html` did not make A3q fail).
- **G07-AC-7** — `fixtures/evidence/httpforever.raw.html` and `httpforever.style.css` are untouched copies of the live page's markup and style sheet, and `fixtures/httpforever.html` is the first with the second inlined. *Verify:* unpinned (nothing compares them).

## Risks

- The fuzzer is seeded and bounded (2,000 HTML mutations, 800 blobs, 800 CSS strings, 800 image
  inputs), so it repeats the same inputs on every run: it guards against regressions on those inputs,
  not against new crashes elsewhere.
- A5z's wall-clock budget (150 ms) depends on the machine's speed.
- `fixtures/httpforever.html` is a real-world page: changing it to fit a renderer change defeats its
  purpose as a fidelity reference.
- `fixtures/httpforever.html` and `fixtures/evidence/httpforever.raw.html` and `httpforever.style.css` are
  copies of a third party's page, which says "Created by Scott Helme · Licensed CC BY-SA 4.0";
  `httpforever.chrome-reference.pdf` is a capture of it. The repository has no licence or attribution note
  for them.
- `fixtures/evidence/README.md` is stale: it says no golden has been blessed for `css1-float-5526c`, but
  `goldens/css1-float-5526c.png` and its `accept.sh` check (A3z, G05) exist.
- A golden is blessed only after its render is measured and verified (AGENTS.md non-negotiable 4).
