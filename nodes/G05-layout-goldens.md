# G05 — layout-goldens

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| done | D01, D02, S06, S07, L01, L04, L05, R01, R02, R03, B02, H05 | G07 | M |

**Owns:** `tests/flex_polite_golden.rs`, `tests/grid_golden.rs`, `tests/css1_float_golden.rs`, `tests/hr_rule_golden.rs`, `tests/table_border_golden.rs`, `tests/table_spacing_golden.rs`, `fixtures/flex-polite.html`, `fixtures/grid.html`, `fixtures/css1-float-5526c.html`, `fixtures/evidence/css1-float-5526c.*`, `fixtures/hr-rule.html`, `fixtures/table-border.html`, `fixtures/table-spacing.html`, `fixtures/pos-*`, `fixtures/z-*`, `fixtures/gc-*`, `fixtures/bc-*`, `fixtures/viewport-clip.html`, `fixtures/acid2.html`, `goldens/flex-polite.png`, `goldens/grid.png`, `goldens/css1-float-5526c.png`, `goldens/css1-float-5526c.pre-lodestone.png`, `goldens/hr-rule.*`, `goldens/table-border.*`, `goldens/table-spacing.*`, `goldens/pos-*`, `goldens/z-*`, `goldens/gc-*`, `goldens/bc-*`, `goldens/viewport-clip.png`, `goldens/acid2-scrolled.png`

## Purpose

Imported from the code. The goldens of CSS layout: flex, grid, floats, rules, tables, positioning,
stacking, generated content, box constraints, the fixed viewport and Acid2.

- **Through the library** (parse, cascade with author sheets, box tree, layout, then `backend::raster` at an
  800 px viewport compared by decoded RGBA pixels, or `backend::tty` at 80 columns compared exactly):
  `tests/flex_polite_golden.rs` (`flex-polite.html`, a blog page laid out with flexbox, against
  `flex-polite.png`), `tests/grid_golden.rs` (`grid.html`, a `repeat(auto-fill, minmax(200px, 1fr))` card
  grid, against `grid.png`), `tests/css1_float_golden.rs` (`css1-float-5526c.html` against
  `css1-float-5526c.png`), and `tests/hr_rule_golden.rs`, `tests/table_border_golden.rs` and
  `tests/table_spacing_golden.rs`, each against a `.txt` and a `.png` golden. Each file also has tests of
  what the image must show (regions side by side, the gray rule, the ruled table and so on).
- **Through the binary**, byte-compared by `accept.sh --tty-only` (B02): A3g (`flex-polite`), A3z
  (`css1-float-5526c`), A5c–A5g (the positioning micro-fixtures `pos-absolute`, `pos-relative`, `pos-fixed`,
  `pos-auto-inset`, `pos-nested`), A5h–A5j (`z-order`, `z-negative`, `z-tie`), A5k–A5m (the generated-content
  fixtures `gc-before-string`, `gc-empty-box`, `gc-none`), A5o and A5p (`bc-minmax`, `bc-overflow`), A5v
  (`viewport-clip.html` with `--viewport-height`) and A5w (`acid2.html` at 800×600 scrolled to `#top`, against
  `acid2-scrolled.png`). A5t only checks that `acid2.html` renders to a non-empty PNG. `table-border.html`
  and `table-spacing.html` are also in A3q's contrast corpus (G07).
- **`fixtures/evidence/`** for the CSS1 float test: `css1-float-5526c.reference.gif`, the W3C's own
  reference rendering, and `css1-float-5526c.diagnosis.md`, the diagnosis of the block-level float gap.
  `fixtures/css1-float-5526c.html` is described there as a byte-for-byte copy of the W3C's `test5526c.htm`.
  `fixtures/evidence/README.md` (G07) describes both evidence sets.

## Tests

The six test files above (5, 4, 2, 4, 4 and 4 tests) and `accept.sh --tty-only`'s A3g, A3z, A5c–A5p (A5n
aside), A5t, A5v and A5w. S04, S06, L04 and L05 cite several of them.

## Changes

none: imported

## Gate

- **G05-AC-1** — `fixtures/flex-polite.html`, `grid.html` and `css1-float-5526c.html` render at 800 px to the pixels of `goldens/flex-polite.png`, `grid.png` and `css1-float-5526c.png`. *Verify:* `cargo test --locked --jobs 2 --test flex_polite_golden --test grid_golden --test css1_float_golden -- --exact --test-threads=2 flex_polite_png_matches_golden_pixels grid_fixture_png_matches_golden_pixels css1_float_fixture_png_matches_golden_pixels` exits 0.
- **G05-AC-2** — `fixtures/hr-rule.html`, `table-border.html` and `table-spacing.html` render at 80 columns exactly as `goldens/hr-rule.txt`, `table-border.txt` and `table-spacing.txt`. *Verify:* `cargo test --locked --jobs 2 --test hr_rule_golden --test table_border_golden --test table_spacing_golden -- --exact --test-threads=2 hr_rule_fixture_tty_dump_matches_golden table_border_fixture_tty_dump_matches_golden table_spacing_fixture_tty_dump_matches_golden` exits 0.
- **G05-AC-3** — The same three fixtures render at 800 px to the pixels of `goldens/hr-rule.png`, `table-border.png` and `table-spacing.png`. *Verify:* `cargo test --locked --jobs 2 --test hr_rule_golden --test table_border_golden --test table_spacing_golden -- --exact --test-threads=2 hr_rule_fixture_png_matches_golden_pixels table_border_fixture_png_matches_golden_pixels table_spacing_fixture_png_matches_golden_pixels` exits 0.
- **G05-AC-4** — The binary's `--dump-png` of `flex-polite`, `css1-float-5526c`, the five `pos-*`, the three `z-*`, the three `gc-*` and the two `bc-*` fixtures is byte-identical to its golden. *Verify:* `CARGO_BUILD_JOBS=2 ./accept.sh --tty-only` prints `PASS A3g`, `PASS A3z`, `PASS A5c`, `PASS A5d`, `PASS A5e`, `PASS A5f`, `PASS A5g`, `PASS A5h`, `PASS A5i`, `PASS A5j`, `PASS A5k`, `PASS A5l`, `PASS A5m`, `PASS A5o` and `PASS A5p`.
- **G05-AC-5** — `fixtures/viewport-clip.html` with `--viewport-height`, and `fixtures/acid2.html` at 800×600 scrolled to `#top`, dump byte-identical to `goldens/viewport-clip.png` and `goldens/acid2-scrolled.png`. *Verify:* `CARGO_BUILD_JOBS=2 ./accept.sh --tty-only` prints `PASS A5v` and `PASS A5w`.
- **G05-AC-6** — Every test in the six test files passes. *Verify:* `cargo test --locked --jobs 2 --test flex_polite_golden --test grid_golden --test css1_float_golden --test hr_rule_golden --test table_border_golden --test table_spacing_golden -- --test-threads=2` exits 0.
- **G05-AC-7** — `fixtures/acid2.html` renders to a non-empty PNG. *Verify:* unpinned (A5t passes it, but no scratch edit of the fixture makes the render empty; a crash or an empty output would fail it).
- **G05-AC-8** — `fixtures/css1-float-5526c.html` is byte-identical to the W3C's `test5526c.htm`, and `fixtures/evidence/css1-float-5526c.reference.gif` to its `sec5526c.gif`. *Verify:* unpinned (nothing compares them with the upstream files).

## Risks

- `goldens/css1-float-5526c.png` is Stele's own render: it proves stability, not conformance to the W3C
  reference, which nothing compares it with.
- Acid2's golden proves that the smiley composes as it was measured before blessing, not that it matches
  the WaSP reference pixel for pixel.
- The library tests compare decoded pixels and `accept.sh` compares bytes, so a PNG encoder change can fail
  the `accept.sh` checks while the library tests still pass.
- `fixtures/css1-float-5526c.html` and `fixtures/evidence/css1-float-5526c.reference.gif` are copies from
  the W3C CSS1 test suite (`fixtures/evidence/README.md`), and `fixtures/acid2.html` is a copy of the Acid2
  test page. The repository records no licence for them.
- A golden is blessed only after its render is measured and verified (AGENTS.md non-negotiable 4).
