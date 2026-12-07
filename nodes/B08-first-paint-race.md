# B08 — first-paint-race

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| build | B03, G02, G04, G07 | B09 | L |

**Owns:** `tools/first-paint-race/`, `tests/first_paint_race.rs`, `docs/evidence/first-paint-race.md`, `docs/evidence/first-paint-race/before.csv`, `docs/evidence/first-paint-race/detector-check/`
**Resolves:** #142

## Purpose

Charter K1 says first paint of a text document must beat Navigator 4 on identical hardware, with a
target of under 1 s from Enter to readable text. Charter M7 sets that record on real 486 hardware. This
node builds the emulated rehearsal of M7: a harness that races Stele against Netscape 4 to first paint
on one emulated 486. It also records the **"before"** race on the Stele built from
`35e2a9833fe34ec1373f26a40bce0fba0f080ffd` (`35e2a98`), the build before the protolith migration
(`SPEC.md` D1). `a20d7b4` merged after `35e2a98` and before R07, and it adds only
`fixtures/THIRD-PARTY.md` and a test, so the binary's sources are the same. B09 races the build after
the migration on the same harness, and the two records show what moving to protolith costs or saves.
This is a rehearsal and not the record: the record stays M7's, set on real hardware.

The setup is the owner's (`SPEC.md` D8). The owner's comment on issue #142 describes the runtime that
Communicator 4.8 needed on The Monolith under QEMU. The owner's phonolite repository times code on an
emulated 486 in 86Box (`tools/bench-86box.sh`), and this harness follows that model.

B08 waits for The Monolith (the owner's repository `tuckermclean/themonolith`) to publish a release with
its low-memory kernel, its node B04 `lowmem-kernel`, and races on that release's ISO (Change 1).

Not in scope: changing Stele to win the race, the A5z speed gate, and a verdict on K1. A loss or a
regression the race finds becomes its own issue.

## Tests

- `tests/first_paint_race.rs` (new):
  - runs `tools/first-paint-race/race.sh` with each input variable unset in turn;
  - lists the files under `tools/first-paint-race/`;
  - reads `docs/evidence/first-paint-race.md` and `docs/evidence/first-paint-race/before.csv`, and
    recomputes every row of the record's `## Before` table from the CSV. It reads only the record's four
    sections (`## Raced`, `## Machine`, `## Detector check` and `## Before`), and from each only the text
    up to the next `## ` heading, so a section added later does not change its result.
- Red target: `cargo test --locked --jobs 2 --test first_paint_race -- --test-threads=2`.
- The race itself runs locally, in the node's session, and not in CI (D8): CI cannot carry Netscape or
  the ROMs, and each run takes minutes of emulation. Its evidence is the committed record, the CSV and
  the captures, plus the session's run log summarised in the PR.

## Changes

1. **Inputs.** The session first checks that the ISO's release exists: it lists The Monolith's releases,
   prereleases included, and takes the newest whose tag contains the merge commit of themonolith's B04
   (`git merge-base --is-ancestor <B04 merge> <tag>` in a clone of themonolith). If B04 has not merged,
   or no release tag contains it, the session stops before it creates its branch and asks the owner,
   which holds the node until a release ships. Six environment variables give the harness its inputs.
   Each names one file. The files live outside the repository in `~/.local/share/stele-race/`, and none
   is committed:
   - `STELE_RACE_NETSCAPE`: the Netscape tarball, downloaded by the session from the Internet Archive;
   - `STELE_RACE_KIT`: the Netscape kit image that `build-netscape-kit.sh` writes (Change 2);
   - `STELE_RACE_86BOX`: 86Box 6.0's Linux AppImage, `86Box-Linux-x86_64-b9001.AppImage` from 86Box's
     `v6.0` release, the version phonolite's bench pins;
   - `STELE_RACE_ROMS`: the ROM set's release zip, `v6.0.zip` from the `v6.0` tag of 86Box's `roms`
     repository, as phonolite's bench fetches it. `race.sh` unpacks it into a scratch folder and passes
     that folder to 86Box's `-R`;
   - `MONOLITH_ISO`: that release's ISO asset, `themonolith-<version>.iso`: the CD with B04's low-memory
     kernel and its `lowmem` boot entry, the TinyX `Xfbdev` server and `dwm`. The session downloads the
     asset and the release's `SHA256SUMS`, and stops if the asset's sha256 differs from its line there.
     It builds no ISO and races on no other one;
   - `STELE_RACE_STELE`: the `stele-i486` under test.

   The session saves CI's `stele-i486` artifact from `35e2a98` there first. If that artifact has expired,
   it rebuilds the binary in CI from that commit, and the record says which of the two it used. Before
   starting an emulator, `tools/first-paint-race/race.sh` checks that every variable names an existing
   file. If one does not, it exits non-zero and names the variable. *B08-AC-1, B08-AC-2, B08-AC-4, B08-AC-6.*
2. **The Netscape kit.** `tools/first-paint-race/build-netscape-kit.sh` builds the Netscape runtime kit
   into a disk image at the path `STELE_RACE_KIT` names, outside the repository, from the `mozwoody`
   container (`debian/eol:woody`) and the tarball. The kit holds:
   - woody's glibc 2.2.5 with its DNS lookup libraries, the XFree86 4.1 X libraries and
     `libstdc++-libc6.1-1.so.2`;
   - the X locale data, with `XLOCALEDIR` and `XNLSPATH` set;
   - the 75dpi Adobe bitmap fonts on the X server's font path;
   - `/lib/ld-linux.so.2` linked to woody's loader;
   - a launcher that sets `LD_LIBRARY_PATH`;
   - a ready-made `~/.netscape/{cache,archive}`, with the licence accepted once on the image.

   Navigator 4.08 races. If it does not start on this kit, Communicator 4.8 races instead, and the record
   names the build and the reason. Once the licence is accepted, the image is not written again. Netscape
   writes `~/.netscape` on every start, so before each boot `race.sh` hashes the kit image, writes the
   hash to the run log, and gives the guest a fresh copy of the image; the original is never attached.
   Every boot of the race therefore starts from the image whose sha256 the record names. *B08-AC-3, B08-AC-6.*
3. **The machine.** `tools/first-paint-race/` holds the 86Box machine configuration:
   - an ASUS 486SP3G with an Award BIOS, its CMOS committed as `486sp3g.nvr`;
   - an i486DX2/66 CPU and 32 MB of RAM, with no swap;
   - a PCI video card with a VBE 2.0 linear framebuffer, such as an S3 Trio64, so that `vga=788` gives
     800×600×16. If no card on that board gives that mode, both browsers race at 640×480×16, and the
     record says why.

   86Box runs under Xvfb on the host. The guest boots The Monolith's CD from the ISOLINUX entry the record
   names for each RAM size and starts Xfbdev and dwm. The pages, with the files they reference, are on a
   local disk and opened as `file://` URLs. *B08-AC-4.*
4. **The launcher and the detector**, both in the guest.
   - **Cold and warm runs.** For a cold run, the launcher first drops the caches
     (`echo 3 > /proc/sys/vm/drop_caches`). A warm run relaunches the browser at once.
   - **Timing.** The launcher reads t0 from the guest's monotonic clock just before it starts the browser
     with the page's `file://` URL: Stele as `stele --x11 <url>`, Netscape through the kit's launcher.
     Both windows have the same size.
   - **Detection.** The detector reads the framebuffer at low priority, with the same polling interval
     for both browsers. t1 is the first frame in which the page's first line of text shows as it does in
     the settled page; the browser's own chrome does not count.
   - **Output.** Each run's time, t1 − t0 in milliseconds, reaches the host and becomes one row of the
     CSV. *B08-AC-5, B08-AC-7.*
5. **The detector check.** Before any timed run, the detector is checked against hand-checked captures
   for each browser and each page. Two captures are committed under
   `docs/evidence/first-paint-race/detector-check/`: the frame the detector fired on, which shows the
   page's first text line, and the frame before it, which does not. Each capture is a PNG cropped to the
   browser window's page area, without its chrome, and both frames of a pair use the same rectangle.
   *B08-AC-5.*
6. **The "before" race.** Four pages: `fixtures/basic.html` (K1's text document),
   `fixtures/kitchen-sink.html`, `fixtures/tables.html` and `fixtures/images.html`. For each page and
   each browser at 32 MB, five cold runs and five warm runs. Stele also gets the same runs at 16 MB if
   the release's `lowmem` entry boots at 16 MB and starts X. If it does not, the record says so and how it
   failed. Every run is a row of `docs/evidence/first-paint-race/before.csv`. *B08-AC-7.*
7. **The record.** `docs/evidence/first-paint-race.md` has four sections, with these headings in this
   order:
   - `## Raced`: the Stele commit, the binary's sha256 and source, the Netscape build, and the sha256
     values of the Netscape tarball and the kit image;
   - `## Machine`: the machine and the harness settings;
   - `## Detector check`: the detector check;
   - `## Before`: the "before" table.

   It reports the numbers and gives no verdict. B09 keeps its own record in a file of its own and changes
   nothing in this one. *B08-AC-4, B08-AC-5, B08-AC-6, B08-AC-8.*
8. **The scope.** The node changes only the files it owns. *B08-AC-9.*

## Gate

- **B08-AC-1** — `tools/first-paint-race/race.sh` checks its inputs before it starts any emulator. With any one of `STELE_RACE_NETSCAPE`, `STELE_RACE_KIT`, `STELE_RACE_86BOX`, `STELE_RACE_ROMS`, `MONOLITH_ISO` and `STELE_RACE_STELE` unset, or naming a path that does not exist, it exits non-zero and names that variable on stderr. *Verify:* `cargo test --locked --jobs 2 --test first_paint_race -- --test-threads=2` exits 0.
- **B08-AC-2** — `tools/first-paint-race/` carries none of the inputs. Every file in it is UTF-8 text except `486sp3g.nvr`, no file is over 64 KiB, and none is an ELF binary, a tarball, a ROM, a disk image or an ISO. *Verify:* `cargo test --locked --jobs 2 --test first_paint_race -- --test-threads=2` exits 0.
- **B08-AC-3** — `build-netscape-kit.sh`, run with the `mozwoody` container and the tarball named by `STELE_RACE_NETSCAPE`, builds the kit image. Netscape started from that image in the guest opens `file:///…/basic.html` without stopping at any dialog, and the record's `## Raced` section names the kit image's sha256. *Verify:* the session's run of the script and a guest capture of the Netscape window showing the page, both recorded in the PR.
- **B08-AC-4** — The record's `## Machine` section names the machine: 86Box's version (6.0) and the AppImage's sha256 and the ROM zip's name and sha256; the board (ASUS 486SP3G), the CPU (i486DX2/66), the RAM (32 MB, no swap) and the video card; the framebuffer mode (800×600×16, or 640×480×16 and why); The Monolith release's tag, the ISO asset's name and its sha256, equal to that asset's line in the release's `SHA256SUMS`, and the ISOLINUX entry and kernel boot options for each RAM size; and the X server, the window manager, the browsers' window size and the detector's polling interval. *Verify:* `cargo test --locked --jobs 2 --test first_paint_race -- --test-threads=2` exits 0 (each field is present), and the reviewer reads the values, compares the ISO's sha256 with the release's `SHA256SUMS`, and checks that the tag contains themonolith's B04 merge commit.
- **B08-AC-5** — The record's `## Detector check` section holds the detector check for each browser and each page: the detected time and the two committed captures it names. Each capture is cropped to the page area. The frame the detector fired on shows the page's first text line, and the frame before it does not. Every capture that section names exists under `docs/evidence/first-paint-race/detector-check/`. *Verify:* `cargo test --locked --jobs 2 --test first_paint_race -- --test-threads=2` exits 0 (the files exist), and the reviewer opens each pair.
- **B08-AC-6** — The record's `## Raced` section names what raced: the Stele commit `35e2a9833fe34ec1373f26a40bce0fba0f080ffd`; the `stele-i486`'s sha256 and where it came from (the CI run of the saved artifact, or the rebuild); the Netscape build (Navigator 4.08, or Communicator 4.8 with the reason 4.08 did not start); and the sha256 values of the Netscape tarball and the kit image. *Verify:* `cargo test --locked --jobs 2 --test first_paint_race -- --test-threads=2` exits 0 (the commit, three 64-hex sha256 values, and a Netscape build of 4.08, or of 4.8 with a reason).
- **B08-AC-7** — `docs/evidence/first-paint-race/before.csv` has a header row and one row per run, with the columns `page,browser,ram_mb,start,run,ms`. At 32 MB it has, for each of the four pages and both browsers, five `cold` runs and five `warm` runs. For Stele at 16 MB it has either five cold and five warm runs for each page, or no rows, in which case the record states that the 16 MB kernel did not boot. *Verify:* `cargo test --locked --jobs 2 --test first_paint_race -- --test-threads=2` exits 0.
- **B08-AC-8** — The record has the sections `## Raced`, `## Machine`, `## Detector check` and `## Before`, in that order, and the test reads only those four. The `## Before` table has one row for each page, browser, RAM size and start (cold or warm) in the CSV. Each row gives the median, the minimum, the maximum and the number of runs in milliseconds, and each value equals the one recomputed from `before.csv`. The record gives no verdict on K1's target or on which browser won. *Verify:* `cargo test --locked --jobs 2 --test first_paint_race -- --test-threads=2` exits 0, and the reviewer reads the record for a verdict.
- **B08-AC-9** — The node changes no file outside its **Owns** line. Nothing under `src/`, `Cargo.toml`, `Cargo.lock`, `accept.sh`, `.github/`, `fixtures/` or `goldens/` changes. *Verify:* `git diff --stat origin/main...HEAD` lists only owned paths.

## Risks

- **The "before" binary expires.** CI's `stele-i486` from `35e2a98` was built in `m0-acceptance` run
  46691912925 on 2026-12-01. `m0-acceptance.yml` sets no `retention-days`, so the artifact lasts about
  90 days, to about 2027-03-01. Save it first. A rebuild from the commit relies on the pinned toolchain
  for reproducibility, and its sha256 may differ from the artifact's, so the record says which binary
  raced.
- **Navigator 4.08 may need a different runtime** from woody's glibc 2.2.5, because its Linux builds
  target libc5 or glibc 2.0. The fallback is Communicator 4.8 (D8). Both runs use the same build.
- **Netscape's memory in 86Box is unproven.** Communicator 4.8 ran at 28 MB with no swap under QEMU. If
  neither build starts at 32 MB in 86Box, the session stops and asks the owner, because the machine
  profile is the owner's decision (D8). It does not change the profile on its own.
- **The race is slow.** About 80 timed runs at 32 MB, plus up to 40 at 16 MB, each minutes of emulation.
  The session plans for hours of unattended running, with the host idle while the CD boots (ISOLINUX
  times out to the default entry on a busy host).
- **The detector could favour one browser.** It must cost the same for both: one polling interval, one
  priority, both recorded. The hand-checked captures are the check on what it detects.
- **CI checks only the record's consistency.** The gate's test proves the record matches its CSV and
  names its inputs; it does not prove the timings. The reviewer relies on the captures and the session's
  log.
- **B08 waits on another repository.** On 2026-12-07 The Monolith's only release, `v0.2.0-alpha2`,
  predates its B04, which is still planned behind M04 and others, and the scheduler cannot see a release
  in another repository. Until one ships, a session that starts B08 stops and asks (Change 1). The wait
  may outlast the "before" artifact (about 2027-03-01); the rebuild from `35e2a98` covers that.
- **B04 proves a shell at 16 MB under QEMU, not X.** Whether the `lowmem` entry runs X and Stele at 16 MB
  in 86Box is unknown: the 16 MB rows have their way out (Change 6), and the 32 MB race boots the
  release's default entry.
- **Licences.** Netscape, the 86Box ROMs and the ISO stay outside the repository. Only the CMOS file
  `486sp3g.nvr` is committed, as phonolite does.
- **Size:** no change to `stele-i486`.
