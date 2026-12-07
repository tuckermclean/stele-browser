# Stele: specification

## 1. What this is

Stele is the finished document-web browser for the 486 that [`stele-charter.md`](stele-charter.md)
founds: one static i486 musl binary that fetches, parses, styles, lays out and renders the document
web, with no JavaScript by construction, and fits on a 1.44 MB floppy. The charter is the
constitution: its kill conditions (K1–K4), its covenant (C1–C11) and its record "What Stele Speaks"
(C2's adopted amendments) define what Stele is and what it renders. This file points to the charter
and does not copy it. [`stele-build-brief.md`](stele-build-brief.md) is the process document; the
charter wins on principle, the brief on process.

**Non-goals** (charter K3): no JavaScript, no Java, no plugins, no updater, no telemetry. They are not
declined features: the document AST has no variant that could carry them.

## 2. Principles

Every node keeps these. They are AGENTS.md's non-negotiables, with the charter's covenant behind them.

1. **No JavaScript, by construction.** The document AST (`src/dom/`) is a closed sum type with no
   variant for executable anything (charter C3). No node adds one.
2. **The 1.44 MB floppy (1,474,560 bytes) is the real ceiling**, tighter than A2's 2,000,000-byte
   hard fail. Every dependency, feature and decoder is priced against it. Every node PR reports the
   `stele-i486` size and its delta, measured from CI's A2 line, never guessed.
3. **CI compiles the i486 build.** The cross build (`-Zbuild-std` in the pinned `monolith-builder`
   image) and the `accept` job run in CI, not in a session.
4. **Golden discipline.** Goldens are byte-compared. A changed render is measured and pixel-verified
   as correct before it is blessed; a golden is never re-blessed to turn CI green, and a regression is
   never blessed away.
5. **Test-first, root-cause-first.** Every behavioural change lands with a failing test first; every
   bug is root-caused before it is fixed. Three failed fixes in a row mean the design is questioned.
6. **The dialect is amended, never drifted.** Whatever makes Stele speak something new (a CSS
   property, an element, a behaviour) is first recorded in the charter's C2 adopted-amendments record,
   with its size price, in the spec PR that plans the node, before the code lands.
7. **The covenant holds**: one static binary (C1), `panic=abort` (C4), plain-file state (C6), fully
   attested dependencies (C8), one pinned toolchain (C9), the speed budget (C10), build provenance
   (C11).

## 3. State

**Done** (everything on the default branch). REPORT.md's status: M0–M5, the hardening core, the X11
backend, Acid2 "composes" (not byte-exact). Since REPORT.md was written: the A5z speed gate, the A2
floppy warning (A2 warns over the floppy and fails over 2,000,000 bytes), client-side image maps
(charter K2) and the bootstrap of the A6 audit tools from `ci/`. REPORT.md is a dated release summary
and is behind on these (it also calls the A6 ceremony A7).

**Planned**, in this order (the owner's answers to the plan's questions); each is a node in
`docs/graph.yaml`, and the graph lists them in this order:

1. **B04, the A1 fix for issue #117**, with `runs-on` pinned to `ubuntu-26.04` in both workflows. A1 checks
   nothing while its CI failure is listed in `gate.known_red`, so it comes first. See decision D5.
2. **B05** (issue #122, the dead cargo-audit fallback) and **G08** (issue #139, the third-party fixtures'
   attribution): small and independent.
3. **H06, the session cache** (issue #121), so a resize stops re-fetching.
4. **The protolith migration** (issue #131, decision D1): R07 the dependency and the X11 window, R08 the
   framebuffer output, H07 the backend choice, T04 the font, R09 the chrome, R10 the page's form controls.
5. **H08, animated GIFs in the X11 window** (issue #119), written once on protolith's X11 and on H06's cache.
6. **B06, the builder pin** and the audit-tool image layer (issue #120), then **B07, the A6 attestation
   ceremony** (issue #118), so protolith enters C8 once.
7. **The first-paint race against Netscape 4** (issue #142, decision D8), the emulated rehearsal of charter M7:
   **B08** builds the harness and records the "before" race on the build from `35e2a98`, before the migration,
   once The Monolith publishes a release with its low-memory kernel (themonolith's B04); **B09** races the
   build after the migration once R10 and H07 have merged.

Each of these becomes a node once an issue asks for it: **cookie-jar file persistence** (charter C6: the jar
exists and is wired into HTTP; it is not saved across invocations); **rendering fidelity nits** (`&nbsp;` as a
non-collapsing space, CMYK and 16-bit JPEG, APNG); **charter M6, Transcript + Provenance** (charter C7).

**Later, not planned**: the Lua chair (C5), the Transcript pane, the no-libc spike, the K1 iron run on
real 486 hardware.

## 4. Architecture

One crate, `stele` (library and binary), Rust 2021 on the nightly pinned in `rust-toolchain.toml`.
Dependencies are few and priced (`Cargo.toml`): taffy with trimmed features, gif, jpeg-decoder, png,
rustix; protolith (a git dependency pinned to one commit) joins them with node R07 (decision D1).

- `src/dom/`, `src/dom_util.rs`: the HTML parser and the closed document AST.
- `src/style/`, `src/stylesheets.rs`: CSS parsing, cascade, computed style, media queries.
- `src/text/`: text metrics, the embedded Terminus bitmap font (`terminus_glyphs.rs` is generated by
  `tools/gen-terminus-glyphs.py` from `third_party/terminus-font/`) and the transliteration fallback.
- `src/img/`, `src/images.rs`, `src/bg_images.rs`: GIF, JPEG and PNG decoding and image loading.
- `src/layout/`: the box tree, block and inline flow, floats, tables and image maps; taffy does the
  box math.
- `src/fetch/`: `file:`, `data:`, `about:`, HTTP/1.1, HTTPS, URLs, cookies, the attestation page (`attestations_data.rs`
  is generated by `tools/gen-attestations.py`; `assets/attestations.html` is its page).
- `src/backend/`, `src/surface/`: the tty, framebuffer, X11 and headless raster backends, the chrome
  and the address bar, and the memory surface.
- `src/main.rs`, `src/lib.rs`, `src/browser.rs`, `src/form.rs`, `src/frames.rs`: the binary, the
  library root, the browser loop, forms and frames.
- `tests/` (integration tests against the library's public API or the binary), `fixtures/` (HTML and
  image inputs), `goldens/` (byte-compared reference renders, `.txt` and `.png`).
- Build and CI: `.cargo/`, `targets/` (the i486 target JSON), `rust-toolchain.toml`, `accept.sh` (the
  definition of done, checks A1–A7), `ci/`, `.github/workflows/`, `tools/render-gallery.sh`.

`docs/graph.yaml` holds the gate, the paths out of scope and the nodes. Out of scope:
`docs/superpowers/` (design and plan docs of merged packets, kept as history), `JOURNAL.md` (the
frozen log; the merged node PRs and the graph are the log now) and `LICENSE`.

## 5. Node spec template

Every node spec `nodes/<ID>-<name>.md` has the title `# <ID> — <name>`, the header row
`| Track | Deps | Unlocks | Size |`, a line `**Owns:**` naming in backticks the globs of the paths the
node creates or changes, a line `**Resolves:** #<n>` when the node is drafted from an issue, and these
headings:

- `## Purpose`: why the node exists and what it builds on.
- `## Tests`: the test files the node adds and its red target (a command that exits non-zero before
  the node's change and 0 after).
- `## Changes`: numbered, each naming the criterion it produces (`*<ID>-AC-n.*`), and, for a change
  to the dialect, the C2 amendment it carries out.
- `## Gate`: the criteria, one line each, `- **<ID>-AC-<n>** — <statement> *Verify:* <command>`,
  numbered from 1.
- `## Risks`: including the expected size price against the floppy.

## 6. Open decisions (defaults apply until the owner changes them)

- **D1. Migrating the UI toolkit to Protolith: decided.** The owner chose the migration itself (issue #131,
  2026-11-27), so no evaluation node is planned. Stele stops keeping its own copy of what protolith does, in the
  nodes R07, R08, H07, T04, R09 and R10, recorded as `DECISIONS.md` D78: protolith pinned to one full commit;
  `src/surface/` stays Stele's (protolith's canvas is XRGB with no alpha, and Stele's RGBA surface makes the PNG
  goldens); the interactive backend degrades from X11 to the console framebuffer to the terminal, and `--x11`,
  `--fb` and `--tty` force one backend without falling back. What protolith lacks (12 px bold Terminus,
  multi-line text editing, a drop-down list) goes to protolith as issues; Stele keeps no local copy.
- **D2. Who writes a golden.** The role guard counts `goldens/` as test data, so the tester writes
  goldens and the implementer cannot. Default: the tester writes the expected golden first where it
  can be written by hand (a `.txt` golden); a `.png` golden that only the new render can produce is
  blessed by the tester after the implementer's change, measured and pixel-verified as principle 4
  asks, and the reviewer checks that measurement.
- **D3. Tests that need a private item.** Default: new tests go in `tests/` against the library's
  public API, or through the binary (`CARGO_BIN_EXE_stele`). A criterion that can be tested only
  through a private item is put to the owner before the node goes on.

- **D4. A5u outside CI.** A5u (`goldens/chrome-basic.png`) fails in every checkout whose path is not
  CI's container path, because `--chrome` puts the fixture's absolute `file://` URL in the address bar.
  It passes in CI. Default: it is listed in `gate.known_red`, so local gate runs are judged without it,
  and CI's `build` job stays the evidence that it passes; a node that makes the chrome screenshot
  independent of the checkout path removes it from the list. Alternative: plan that node first.

- **D5. A1 on Ubuntu 26.04 runners (issue #117).** A1 fails in CI's `accept` job since
  `ubuntu-latest` became Ubuntu 26.04: its `file` prints "Intel i386" for the binary, and `accept.sh`
  greps for "Intel 80386". The binary is fine: A4 passes under `qemu-i386 -cpu 486` in the same job.
  A1's line is listed in `gate.known_red` until the node for issue #117 fixes A1 and removes the
  entry. While it is listed, A1 checks nothing (a dynamically linked binary prints the same line),
  which is why that node comes first.

- **D6. The framebuffer shell's input: decided.** protolith's `fbdev` draws but reads no input, and today the
  framebuffer is reached only by the one-shot `--headless --render-fb`. The owner kept the default (PR 140,
  2026-12-01), built by node H07: the framebuffer step of the backend choice is an interactive shell like the
  terminal shell: the page is painted with Stele's pixel painter onto the framebuffer and redrawn after each key,
  and keys come from the terminal through the terminal shell's own parser and browser core (`src/browser.rs`),
  with the same navigation as the other shells. Not taken: drawing the page once and handing over to the
  terminal shell.

- **D7. Where the attestation ceremony's checksums live: decided** (`DECISIONS.md` D77: vendor at build time,
  commit only the checksums; the owner's Q4 answer). Registry crates are checked against `Cargo.lock`'s
  `checksum`. The owner kept the default (PR 140, 2026-12-01), built by node B07: the packages `Cargo.lock` does
  not checksum (the rust-src std crates, git packages such as protolith) are listed with the checksum of their
  vendored copy in a committed `ci/vendor-checksums.txt`, and the vendor check compares the build-time `vendor/`
  with both. Rejected: checking the std crates against the pinned toolchain's own `Cargo.lock` and a git package
  against a fresh checkout of its commit, committing nothing new.

- **D8. The first-paint race's setup: decided** (the owner's answers on issue #142, 2026-12-03). The race is
  local, not in CI, and timed by the guest's clock, so a busy host does not stretch it. The settings, which B08
  and B09 share:
  - **Netscape.** Navigator 4.08 races. If it does not start on the woody runtime kit, Communicator 4.8 races
    instead, with the reason recorded.
  - **Inputs.** The inputs that are not free software, and the "before" binary, are kept in
    `~/.local/share/stele-race/` and passed as environment variables. None is committed, and the record gives
    each one's sha256. The Monolith ISO is the ISO asset of the newest release of The Monolith whose tag
    contains its B04 `lowmem-kernel`, checked against that release's `SHA256SUMS` (the owner's answer on
    issue #142, 2026-12-07); B08 waits for that release. The Netscape kit image is never attached itself:
    each boot gets a fresh copy, so its sha256 holds across runs.
  - **Emulator.** 86Box 6.0 with the `v6.0` ROM set as its release zip, the versions phonolite pins, set up
    like phonolite's bench: an ASUS 486SP3G with its CMOS committed as an `.nvr`,
    under Xvfb, with an i486DX2/66 CPU. The video card gives 800×600×16 through a VBE 2.0 linear framebuffer,
    or else both browsers race at 640×480×16 and the record says why.
  - **Memory.** Both browsers race at 32 MB with no swap. Stele gets a 16 MB row too if the low-memory
    kernel boots at 16 MB.
  - **Pages and runs.** The pages are `basic`, `kitchen-sink`, `tables` and `images`, opened as `file://`
    URLs, with five cold and five warm runs each.
  - **Detection.** One in-guest detector serves both browsers, checked against hand-checked captures
    before any timed run.
  - **The records.** B08 and B09 each keep their own record, with fixed section headings. Each gives the
    median and the spread, and no verdict on K1.

  Rejected: racing at 24 MB or 16 MB with swap (mostly a timing of the emulated disk); QEMU (not
  timing-faithful); one node that waits for the whole migration.

## 7. Conventions

- Branches: `node/<ID>-<name>` for a node, `spec/<topic>` for a spec change. Work outside the graph
  keeps AGENTS.md's packet rules.
- Spec files (AGENTS.md's **Spec files:** line) change only in spec PRs: a dialect amendment to the
  charter's C2 record, and a decision for `DECISIONS.md`, land in the spec PR that plans the node.
- Sizes: S under a day, M two or three days, L more.
- A node is done when its Gate's criteria pass, the gate passes in CI on its PR together with the
  i486 build and the `accept` job (a failure line listed in `gate.known_red` aside), its PR reports
  the `stele-i486` size and delta, and the spec checkers print `PROBLEMS 0`.
