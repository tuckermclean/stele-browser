# B09 — first-paint-race-after

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| build | B08, H07, R10 | none | M |

**Owns:** `docs/evidence/first-paint-race/after.csv`, `docs/evidence/first-paint-race/detector-check-after/`, `tests/first_paint_race_after.rs`
**Resolves:** #142

## Purpose

B08 builds the first-paint race against Netscape 4 and records the **"before"** race, on the Stele built
before the protolith migration. This node races the build **after** the migration on the same harness,
pages, machine profile and Netscape build (`SPEC.md` D8), and puts the two runs side by side in B08's
record. The comparison shows what moving to protolith costs or saves. The migration is done once R10 and
H07 have merged: R10 brings in R07, R09 and T04, and H07 brings in R08.

Not in scope: changing Stele to win the race, and a verdict on charter K1. A regression the comparison
shows becomes its own issue.

## Tests

- `tests/first_paint_race_after.rs` (new): reads `docs/evidence/first-paint-race.md` and
  `docs/evidence/first-paint-race/after.csv`, recomputes the "after" table and the comparison from both
  CSVs, and compares the "after" run's machine fields with the "before" run's.
- Red target: `cargo test --locked --jobs 2 --test first_paint_race_after -- --test-threads=2`.
- As in B08, the race runs locally, in the node's session, and not in CI.

## Changes

1. **The "after" binary.** The session saves the `stele-i486` from CI's `m0-acceptance` run on the `main`
   commit it races to `~/.local/share/stele-race/`. That commit must already contain the merges of R10 and
   H07. The record names the commit, the binary's sha256 and the CI run. *B09-AC-1.*
2. **The same setup.** The race reuses B08's harness, pages, machine profile, Netscape build and kit
   image. Any change B08's harness needs (a fix in `tools/first-paint-race/`, a file B08 owns) is listed
   in the record with its reason. The record's "after" machine fields repeat the "before" ones. *B09-AC-2.*
3. **The detector re-check.** The detector is checked again for Stele's "after" build on each page,
   because its chrome is protolith's now. The pair of captures for each page goes under
   `docs/evidence/first-paint-race/detector-check-after/`. *B09-AC-3.*
4. **The "after" race.** The same runs as B08 for both browsers: four pages, five cold and five warm runs
   each, at 32 MB. Netscape is raced again as the control. Stele's 16 MB runs are repeated if B08 recorded
   them. Each run is a row of `docs/evidence/first-paint-race/after.csv`. *B09-AC-4.*
5. **The comparison.** `docs/evidence/first-paint-race.md` (B08's file) gains the "after" table and a
   comparison table. The comparison has one row for each page, browser, RAM size and start, with the
   "before" median, the "after" median and their difference in milliseconds. It gives no verdict.
   *B09-AC-5.*
6. **The scope.** The node changes only its own files and the B08 files named above. *B09-AC-6.*

## Gate

- **B09-AC-1** — The record names the "after" Stele: a `main` commit that contains the merge commits of both R10 and H07, the `stele-i486`'s sha256, and the CI run it came from. *Verify:* `cargo test --locked --jobs 2 --test first_paint_race_after -- --test-threads=2` exits 0 (a 40-hex commit, a 64-hex sha256 and a run id), and `git merge-base --is-ancestor <merge> <commit>` exits 0 for R10's and H07's merge commits.
- **B09-AC-2** — The "after" run's machine fields in the record equal the "before" run's: the 86Box and ROM set sha256 values, the board, the CPU, the RAM and the video card; the framebuffer mode; the ISO's sha256 and the kernel's boot options; the X server, the window manager, the window size and the detector's polling interval; and the Netscape build and its kit image's sha256. Every harness change since B08 is listed with its reason. *Verify:* `cargo test --locked --jobs 2 --test first_paint_race_after -- --test-threads=2` exits 0, and the reviewer reads the listed changes.
- **B09-AC-3** — The record holds the detector re-check for Stele's "after" build on each page. The frame the detector fired on shows the page's first text line, the frame before it does not, and every capture it names exists under `docs/evidence/first-paint-race/detector-check-after/`. *Verify:* `cargo test --locked --jobs 2 --test first_paint_race_after -- --test-threads=2` exits 0, and the reviewer opens each pair.
- **B09-AC-4** — `docs/evidence/first-paint-race/after.csv` has `before.csv`'s columns. At 32 MB it has five `cold` and five `warm` runs for each of the four pages and both browsers. Its Stele rows at 16 MB match what B08 recorded: five cold and five warm runs per page if B08 has 16 MB rows, and none if B08's kernel did not boot at 16 MB. *Verify:* `cargo test --locked --jobs 2 --test first_paint_race_after -- --test-threads=2` exits 0.
- **B09-AC-5** — The record's "after" table and its comparison table have one row for each page, browser, RAM size and start. Every median, minimum, maximum, run count and difference equals the one recomputed from `before.csv` and `after.csv`. The record gives no verdict on K1's target or on which browser won. *Verify:* `cargo test --locked --jobs 2 --test first_paint_race_after -- --test-threads=2` exits 0, and the reviewer reads the record for a verdict.
- **B09-AC-6** — Outside its **Owns** line, the node changes only `docs/evidence/first-paint-race.md` and, if it must, files under `tools/first-paint-race/`, each listed in the record. Nothing under `src/`, `Cargo.toml`, `Cargo.lock`, `accept.sh`, `.github/`, `fixtures/`, `goldens/` or B08's `before.csv` and `detector-check/` changes. *Verify:* `git diff --stat origin/main...HEAD` lists only those paths.

## Risks

- **The harness can drift between the two runs.** A newer 86Box, a changed kit or a busy host would
  muddy the comparison. Netscape's own before and after numbers are the control: if they differ by more
  than their spread, the record says so.
- **The "after" artifact expires** after about 90 days, like the "before" one. Save it at once.
- **A Stele regression** the comparison shows becomes its own issue, as issue #142 says; this node does
  not fix it.
- **Size:** no change to `stele-i486`.
