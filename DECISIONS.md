# DECISIONS

Forks taken while the operator was away. Each: options, choice, why,
revisit-trigger. Newest first.

## The adoption's plan: the owner's decisions on the open issues (spec PR, 2026-12)

These were decided by the owner on the adoption's issue, answering the plan's questions, and are built by the
graph's planned nodes (`docs/graph.yaml`, `nodes/`).

### D78 — Stele moves to protolith; the interactive backend degrades X11 → framebuffer → terminal
Issue #131 (the owner, 2026-11-27) settles SPEC.md's D1: Stele stops keeping its own copy of what protolith
does (the X11 client, the framebuffer output, the chrome's widgets, the font tables protolith has, the form
controls' interaction state). Options for the split were one large node or one node per piece. **Choice:** one
node per piece, in dependency order: R07 the dependency and `protolith::x11`, R08 `protolith::fbdev`, H07 the
backend choice, T04 the Terminus glyphs where byte-identical (12 px bold stays Stele's until protolith has it),
R09 the chrome (`Button`, `TextField`/`TextEdit`), R10 the page's form controls (`TextField`, `Toggle`,
`Button`, `List`; `raster.rs` still paints them). `src/surface/` stays Stele's: protolith's canvas is XRGB with
no alpha, and Stele's RGBA surface with alpha blending makes the PNG goldens. The protolith dependency is a git
dependency pinned to one full commit. A plain `stele <url>` tries X11 (`$DISPLAY` set and the connection
succeeds), then the console framebuffer, then the terminal shell, with one stderr line per step down. `--x11`,
`--fb` and `--tty` force one backend; a forced backend that cannot open exits non-zero with the reason and does
not fall back. The framebuffer step is an interactive shell: the page is drawn on the framebuffer and keys are
read from the terminal, with the same navigation as the other shells (SPEC.md D6, the owner on PR 140,
2026-12-01). Multi-line `<textarea>` editing and a `<select>` drop-down wait for protolith issues; Stele keeps
no local copy. Revisit-trigger: protolith gains what Stele still keeps (12 px bold, multi-line edit, drop-down),
or a byte-identical golden cannot be kept by a protolith widget.

### D77 — the attestation ceremony vendors at build time and commits only the checksums
Issue #118 (charter C8, brief A6). Options: commit `vendor/` with the rust-src std crates (about 77 MB),
registry crates only (58 MB), or vendor at build time and commit only the checksums. **Choice:** vendor at build
time (`cargo vendor --locked`, rust-src's library crates included) and commit no `vendor/` directory; the
`-Zbuild-std` std crates count as accounted-for dependencies, vendored and pinned by C9's toolchain. The vendor
check accepts a git package only when its lock source pins a full commit SHA and its vendored copy matches that
commit; every other package without a checksum, the root crate `stele` aside, fails. Nothing is published to
crates.io (protolith stays a git dependency). The packages `Cargo.lock` does not checksum (the std crates, git
packages such as protolith) are listed with the checksum of their vendored copy in a committed
`ci/vendor-checksums.txt` (SPEC.md D7, the owner on PR 140, 2026-12-01); checking them instead against the
toolchain's own `Cargo.lock` and a fresh checkout of the git commit, committing nothing new, was rejected.
Revisit-trigger: a build that must work with no network before vendoring, which would need the
vendored tree in the repository.

### D76 — animated GIF frames stay palette-indexed under a 2 MiB budget
Issue #119. Options: 2 MiB of RGBA frames (a 468x60 30-frame banner, 3.4 MB as RGBA, would not animate), 4 MiB
of RGBA frames with no decoder change, or palette-indexed frames under 2 MiB. **Choice:** palette-indexed frames
under a 2 MiB budget for a page's retained frames beyond frame 0: the banner fits in about 0.85 MB, which suits a
16 MB machine, for about 60–100 lines in `img/gif.rs`. Frames are shared by `Rc`, frame 0 is stored once, and a
GIF over the budget shows frame 0 and does not animate. The five in-module test lines the `Rc` change edits (an
added `.into()` in `raster.rs`, `tty.rs` and `main.rs`) are named in H08's spec and approved by the owner on
the node PR. Revisit-trigger: real pages whose animations exceed the budget on the target machine.

### D73 — one monolith-builder pin file, and the audit-tool image layer published by this repository
Issue #120. The builder digest is hard-coded in `build-substrate.yml` and `m0-acceptance.yml`; D74 and D75
anticipate an indirection and an image that carries `cargo-auditable` and `cargo-audit`. Options: Path A (an
in-repo layer on the pinned digest, published by a manual workflow) or D75's Path B (tools baked into the
upstream image). **Choice:** Path A, landed together with the indirection (node B06):
`ci/monolith-builder.image` holds the one digest reference; a `resolve-image` job in both workflows reads it,
requires `^ghcr\.io/tuckermclean/monolith-builder@sha256:[0-9a-f]{64}$`, and feeds `container.image`;
`tools/monolith-builder-audit.Dockerfile` builds `FROM` that digest with one `cargo install --locked --root
/usr/local` per tool at the versions `ci/ensure-audit-tools.sh` pins, with no fallback; and the manual
`rebuild-monolith-builder.yml` publishes it to `ghcr.io/tuckermclean/stele-builder-audit`, a package this
repository owns, not an `:audit` tag in the upstream builder's package. D74's bootstrap stays the floor until a
published audit image is pinned. Revisit-trigger: upstream ships the tools (then Path B, and the layer can go).

## Acceptance — A2 size gate vs. the 1.44 MB floppy line

### D70 — the floppy ceiling is a loud soft warning in A2; the 2.0 MB line stays the hard fail
`accept.sh`'s A2 gate measured the stripped binary against a single `SIZE_BUDGET_BYTES=2,000,000` threshold,
so the 1,474,560-byte floppy ceiling that AGENTS.md non-negotiable #2 calls a non-negotiable appeared nowhere
in CI: any binary up to 2 MB printed a clean PASS with no hint of how close to a floppy it was. Options were
(a) lower the hard fail to 1,474,560 so overage blocks the packet, (b) leave A2 alone and track size by hand,
or (c) split the two numbers by kind. Chose (c), matching the operator's scope call on DCX-76: **crossing the
floppy line is a soft warning, not a refusal.** A2 now keeps `SIZE_BUDGET_BYTES=2,000,000` as an absolute
hard-fail backstop for pathological bloat (an accidental heavy dependency, an unstripped debug build) and adds
`FLOPPY_CEILING_BYTES=1474560`; a binary in `(1474560 .. 2000000]` prints a greppable `A2 WARN: binary exceeds
1.44MB floppy by N bytes` line via a new `warn()` helper and the gate still PASSES. A2 also now prints the
measurement on *every* run as bytes, percent-of-floppy (one decimal, integer math), and remaining headroom —
headroom goes negative once over the line, and that sign is the signal. Rationale for not choosing (a): what
to cut to get back under a floppy is a human scope call about features, and CI refusing the packet forces that
call at the worst possible moment rather than surfacing it. Current HEAD measures 1,377,436 bytes = 93.4% of
the floppy with 97,124 B headroom, so today's CI passes with no warning. REVISIT TRIGGER: if the warn line
starts firing on most packets it has stopped being a signal — that is the moment to make the floppy budget
load-bearing (hard fail) or to formally retire the floppy target, not to raise the number quietly.

## Client-side image maps (charter K2, packet/image-maps, DCX-136)

### D71 — malformed `<area coords>` drops the area; pixel-only hit-testing this packet, no keyboard Tab-per-area
Two forks while implementing `<img usemap>`/`<map>`/`<area>` (HTML 4.01
§13.6.1):

1. **A malformed/wrong-count `coords` on an `<area>`.** Options: (a) drop
   the whole `<area>` from the resolved list (it contributes no hit-test
   region at all); (b) widen it to `Shape::Default` (a whole-image
   catch-all), on the theory that "some region beats none". **Choice: (a).**
   Widening a parse failure into a whole-image catch-all is exactly the kind
   of silent-and-surprising fallback this codebase's totality style avoids
   elsewhere (e.g. `image_map::parse_area`'s sibling functions all fail
   closed, never open) — a typo'd `coords` value should make that ONE region
   inert, not accidentally swallow every click anywhere on the image
   (especially dangerous given first-match-wins: a widened area earlier in
   document order would shadow every real area after it). Revisit-trigger:
   none expected — this matches how real browsers already treat an
   unparseable `<area>` (ignored, not defaulted).
2. **Keyboard/Tab granularity for image maps.** The interactive shell
   (`browser.rs`) has one `Focusable`/Tab-stop per `Interactive`-carrying
   element; an `<img usemap>` is ONE such element (its own `Replaced` box),
   not one per `<area>`. Options: (a) this packet's scope — the whole image
   is one Tab stop, and `Enter`/mouse-click activates it via
   `image_map::hit_test_scaled` (mouse, pixel-accurate) or the first
   `href`-bearing area in document order (keyboard, since there's no pixel
   to hit-test against); (b) synthesize a separate `Focusable` per `<area>`
   so Tab can cycle through individual regions (real per-area keyboard
   accessibility). **Choice: (a)**, per the ticket's own scope call — real
   1996 Navigator-era image maps were mouse-only too, and (b) would need a
   new `Interactive` shape (or a `Focusable` that doesn't map 1:1 to a
   `layout::Fragment`) that's a separable, larger packet, not a corollary of
   the hit-testing/carrier work here. Revisit-trigger: an accessibility
   packet that wants real per-area keyboard navigation — then (b), likely by
   giving `Focusable` an optional `area_index` alongside its existing
   `interactive`/`control_node` fields.

### D72 — `<a href><img usemap></a>` keeps `Interactive::ImageMap`, not the anchor's `Link`
Code review caught a real defect: `box_tree::build_node_inner`'s `is_link`
branch calls `tag_interactive` to propagate `Interactive::Link` onto an
`<a>`'s entire subtree. Before the fix, this was unconditional, so `<a
href="/fallback"><img usemap="#m"></a>` (a common pre-image-map fallback /
dual-purpose authoring pattern) silently overwrote the img's
`Interactive::ImageMap` with the anchor's `Link`, discarding every `<area>`'s
shape and href. **Choice:** `tag_interactive` now returns early (without
recursing further) on any subtree node that already carries
`Interactive::ImageMap`, leaving it untouched. This matches real browsers,
which give an inner `usemap` priority over an enclosing anchor.
Revisit-trigger: none expected — if a future packet adds another carrier
that similarly wants "innermost wins" semantics against an enclosing `<a>`,
extend the same guard rather than special-casing `ImageMap` further.

## Acceptance — A5z speed gate (first paint over kitchen-sink.html)

### D69 — new label A5z for the speed gate; wall-clock is the live gate today, qemu insn-count PENDs until a plugin is wired in
Build brief §0 defines "A5" as a first-paint SPEED budget over
`fixtures/kitchen-sink.html` (< 50M retired instructions under qemu-i386, or
< 150ms host wall-clock) — charter C10's "speed budget in CI forever", and
the only regression fence for K1 (beat Navigator 4 to first paint), the
project's kill condition. `accept.sh` never measured either number; every
packet since M6 (the whole Acid2 program, the X11 work) landed blind on
speed. Two forks:
1. **Label.** `A5a`-`A5x` already exist in `accept.sh` as an unrelated M6
   packet's golden-render checks over the same fixture (they reused the "A5"
   letter before this speed gate existed). Options: (a) renumber those
   checks to free up "A5" for the speed gate; (b) pick an unused sub-label.
   **Choice: (b), `A5z`.** Renumbering churns golden-check history (diff
   noise across every CI run/PR that references those labels) for zero
   behavioral benefit — the labels are just log-line prefixes, not identity.
   `A5y` and `A5z` were both free; `z` was picked as the more conventional
   "last resort" suffix. Revisit-trigger: none expected — labels are
   append-only from here.
2. **Measurement method / where the check actually gates.** The brief
   prefers qemu-i386 retired-instruction count (deterministic across CI
   hardware) but that needs a QEMU TCG plugin reporting an instruction
   count; user-mode `qemu-i386` (the `qemu-user` apt package the `accept`
   CI job installs — see `m0-acceptance.yml`) does not ship one, and
   linux-user mode has no `-icount` (that's a system-emulation-only qemu
   flag). Options: (a) block the gate entirely until a plugin is packaged
   into the CI image; (b) implement the instruction-count method as PEND
   (not FAIL) when no plugin is found, and let the brief's own documented
   fallback — host wall-clock, budget 150ms — be the check that actually
   gates until a plugin exists. **Choice: (b).** A gate that can never run
   until unrelated image work lands is worse than a live-but-less-precise
   one today. The wall-clock fallback runs in the `build` CI job (which has
   `cargo`, via `--tty-only`) against `target/release/stele` — host target,
   not under qemu, since timing an emulated CPU measures qemu overhead, not
   render cost. Both budgets are env-overridable (`SPEED_INSN_BUDGET`,
   `SPEED_WALLCLOCK_BUDGET_MS`) so the gate's failure path can be
   demonstrated without editing the script (see JOURNAL's A5z entry).
   Revisit-trigger: a QEMU TCG instruction-count plugin (e.g. contrib's
   `libinsn.so`, built or packaged) becomes available in the `accept` job's
   image/apt sources — wire it in via `QEMU_INSN_PLUGIN` or one of the
   searched paths in `find_qemu_insn_plugin()`, and the instruction-count
   method takes over as the live gate automatically (no code change needed,
   just infra).

## Chrome — editable address bar + reload

### D68 — editable address bar + reload button in the `--x11` chrome
The chrome address bar becomes editable (click to focus, type, Enter navigates, Esc/click-away cancels) and
gains a reload button, extending the existing `run_x11` keyboard pipeline (the `shell-keyboard` packet already
decodes `KeyPress`; `XIntent::Reload`/F5 already existed). New pure `src/backend/address_edit.rs`
(`AddressEdit { buffer, cursor, focused }`, char-indexed, UTF-8-total, fuzz-tested) is the CI-tested core;
`classify_x11_intent` gained an `address_focused` flag that routes keystrokes to `XIntent::Edit(..)` while
focused; `chrome::draw` renders the live buffer + a caret when focused; a `ChromeLayout.reload` rect (glyph
`'R'`) re-triggers the existing reload path. The X11 event WIRING (focus/blur/commit/reload-click) is
manual-verify, consistent with the rest of `run_x11`; the edit-buffer, keysym-Shift-column, focus routing, and
chrome geometry/paint ARE CI-tested.
DELIBERATE BEHAVIOR CHANGES: (1) the KeyPress `state`/Shift bit is now READ (was parsed-but-discarded), so
Shift-held keys select the shifted keysym (uppercase/symbols) — a side effect is **Shift+Q no longer quits**
the window (Shift previously did nothing; plain `q` still quits when NOT editing). (2) The address bar treats a
typed BARE host (`example.com`) as a WEB address via `normalize_address_input` (prepends `http://`), NOT a
local file — an address bar's expectation, distinct from the CLI's file-path resolution. This also surfaced +
fixed a latent gap: `resolve_url` didn't pass through the `https` scheme (only http/file/about), so a typed
`https://` URL would have been file-mangled. KNOWN MINOR GAPS (revisit triggers): a mouse-wheel spin while the
address bar is focused still scrolls the document under the edit (keyboard scroll is correctly swallowed); no
click-to-position-cursor or horizontal scroll within an over-long field; CapsLock unhandled. Charter: an
interactive-shell (C5) feature, not dialect surface — no C2 amendment.

## Fetch / chrome — `about:` scheme + the `about:attestations` attribution page

### D67 — `about:` scheme handler serving a self-rendered `about:attestations` page (Stele's own license, generated dep roster, Terminus OFL text)
Stele now serves its own attribution page in-process: a new `about:` scheme (`src/fetch/about.rs`, one match
arm in `fetch::fetch`) is infallible over all input (never `Err`, unknown `about:*` paths fall back to a small
unknown-page body) and reached from the `--x11` chrome via a new affordance rect (`ChromeLayout::attest`,
between `address` and `throbber`) that navigates to `Url::new("about:attestations")`. `resolve_url` (`main.rs`)
gained a one-line passthrough fix (`scheme == "about"`) — without it every CLI entry point (`--dump-text`,
`--dump-png`, `--render-fb`, `--x11`) mangled `about:attestations` into a bogus
`file://<cwd>/about:attestations`, making the handler unreachable from any CLI path; a real, previously-latent
bug this packet's own Task 1 test caught red before green. The page body embeds **real per-dependency license
text, not summaries**: `tools/gen-attestations.py` (build-time-only, no new Cargo dependency) walks the real,
i486-target-filtered `cargo metadata` graph from `stele`'s root, excludes proc-macro/build-only and
Windows-only-cfg nodes, and emits a committed `src/fetch/attestations_data.rs` — **24 runtime dependencies**,
content-hash-deduped into **19 distinct license-text blocks** (rustix/linux-raw-sys/serde share one MIT block;
MIT preferred over Apache-2.0 where a crate dual-licenses), each text pre-split into blank-line-delimited
paragraphs by the generator, ~28.8 KB embedded total. That pre-split matters: `about::fetch`'s render step
found (and this page's own regression test pins) that **`white-space: pre` is cascaded but not yet enforced
by `layout::inline`** — a real, previously-undocumented engine gap — so license text is rendered as
`<p>`-per-paragraph sections rather than a single `<pre>` block, which would silently collapse to one run of
whitespace under the current (correct, spec-following) collapsing-whitespace default. Stele's own GPL-3.0
notice ships as a **short in-page notice, not the full license text** (a judgment call, flagged for the
operator, not a legal ruling — mirrors D66's own analogous flag for Terminus's OFL condition 2); Terminus's
`OFL.TXT` ships in full via `include_str!`. `taffy` 0.13.0 publishes no `LICENSE*` file in its crate at all —
its MIT text is pinned from the upstream repository instead (tag `v0.13.0`, commit
`45a56299d366ddb383e593a1f0372158d00e8530`, SHA-256
`f97daf1a0124413dccf399a4e6626b4b74acd05282f80b6d64ac82225650b77a`), the same pin-from-upstream posture D66
used for Terminus's own OFL.TXT. **Incidental fix, not new scope:** running a real `cargo metadata` for the
generator surfaced that `smallvec` — a real, pre-existing transitive dependency pulled in via `taffy`'s grid
feature — was missing from the committed `Cargo.lock`; this diff's `cargo metadata` invocation corrects that
drift (`Cargo.lock` now lists it), it does not add a new dependency. **Charter:** a new URL scheme + a
self-served page (headings, `<p>`, `<ul>`/`<li>` — zero new elements/properties), not new document
vocabulary — the same "transport surface, not dialect surface" category `data:` (Acid2 Packet 4) and `https`
were — **no C2 amendment**. The chrome affordance's click-to-navigate wiring is manual-verify only (no X11
test harness in this repo, same posture as every other `--x11` interaction); its geometry/paint are
CI-golden-tested (non-overlap with `back`/`address`/`throbber`, degenerate-window totality, `draw` guard
clauses). **Size:** reported against the ≈24–28 KB design estimate and the 97,124 B (D66) headroom once the
CI-measured `stele-i486` delta lands (Task 5, not this entry).

## Text — Terminus font replaces font8x8

### D66 — embed a Terminus (OFL-1.1) subset as the render font, dropping font8x8
The crude 8x8 `font8x8` (ASCII+Latin-1) is replaced everywhere by an embedded subset of Terminus 4.49.1
(OFL-1.1): ASCII 0x20-0x7E + Latin-1 0xA0-0xFF, 5 pixel buckets (6x12/8x16/10x20/12x24/16x32) x normal+bold,
generated from the upstream BDFs by `tools/gen-terminus-glyphs.py` (pinned URL + SHA-256
`d961c1b781627bf417f9b340693d64fc219e0113ad3a3af1a3424c7aa373ef79`) into a committed
`src/text/terminus_glyphs.rs`. `TerminusFont` SNAPS a requested `size_px` to the nearest of the 5 buckets
(exact midpoints round UP) rather than continuously scaling one cell — Terminus ships discrete hinted bitmaps,
not one shape to rescale — so `ascent/descent/line-height/advance` are step functions of size. `font-weight:
bold` is now wired to Terminus's real bold weight (`TextRun` gained a weight field; bold was previously
cascaded but never rendered). Glyphs place at `baseline - ascent` (BDF bitmaps encode a real ascent/descent
split, unlike font8x8's bottom-aligned 8-row atlas). 16px (the default) metrics are byte-identical to the old
`vga_8x16`, so non-text layout at the default size is unchanged; sub-14px text (UA h5/h6) now renders at the
12px bucket instead of font8x8's floor-at-16, and >32px clamps to 32px — a deliberate fidelity change that
re-blessed ~25 text goldens (kitchen-sink headings + a benign block-in-inline list-marker reflow).
**Portability:** the embedded subset is the baseline (zero external font dependency on any OS, Linux or not).
The Monolith now shipping full Terminus on disk is an OPTIONAL future enhancement (load fuller coverage/sizes
from the system font where present) — noted, not built. **Licensing:** `third_party/terminus-font/OFL.TXT`
(verbatim) + `NOTICE.md` attribute the subset under OFL-1.1 without misusing the reserved font name;
user-facing attribution lands via the forthcoming attestation modal. **Size:** i486 binary 1,377,436 bytes =
93% of the 1.44MB floppy (~97KB headroom; +~160KB over the ~1.22MB post-size-squeeze baseline). Charter: a font
is a rendering substrate, not dialect surface — no C2 amendment.

## CSS / fetch — Acid2 eyes prerequisites (data: base64 + url() tokenization)

### D65 — data: base64 percent-decode, url() semicolon, dimension-unit case (Acid2 eyes prerequisites; fills/geometry deferred)
Acid2's eyes/fills come from `background:url(data:image/png;base64,…)` PNGs (`.forehead` yellow, `.chin` red
square, the CSS eye tiles) plus a nested `<object data=…>` eye image. Three real, independent bugs blocked
them — all also hit real-world pages, not just Acid2:
1. `fetch::data` decoded a `;base64` payload WITHOUT percent-decoding first — Acid2 (per RFC 3986) escapes
   `+`/`/`/`=` as `%2B`/`%2F`/`%3D`, so every base64 data: image errored at the first escape.
2. the CSS declaration scanner split on a raw `;` with no paren-depth tracking, truncating
   `url(data:…;base64,…)` before its closing `)` (fixed both scan sites in `parser.rs` + `value::
   unquoted_url_token_text`, which also failed closed on the internal `;`).
3. the tokenizer lowercased a `Token::Dimension`'s unit; unquoted `url()` text is reconstructed from the token
   stream, so base64 runs like `…F58BAAT…` (a digit-then-letters "dimension") got case-folded → base64
   corrupt → PNG decode fails. Fixed by preserving unit case in the tokenizer and making the unit CONSUMERS
   case-insensitive (CSS units ARE case-insensitive — strictly more correct).

**Scope, honest:** these are PREREQUISITES. All 985 tests green, but the Acid2 face is NOT visibly improved
yet — after parse/decode/tokenize, the bg-image collect→resolve→tile PAINT chain still has a gap, and beyond
that the em/box-model/float GEOMETRY layer is ~33% oversized (the `font` shorthand doesn't size `em`). A real
smiley is a large multi-gap effort; Milestone A (face composes, D64) stands as the Acid2 result. Fills +
geometry are a deferred, separately-scoped effort (operator chose: ship these wins, pause Acid2). Revisit
trigger: returning to Acid2 fidelity. Charter: no new dialect surface (no new property/keyword/element) —
three bugfixes to existing parse/decode/tokenize paths, not a C2 amendment.

## Layout — scroll-to-fragment render + viewport-anchored `position:fixed`

### D64 — `--scroll-to <id>` + viewport-anchored `position:fixed` compose the Acid2 smiley (Milestone A only)
D63 diagnosed the fixed-viewport clamp as necessary but not sufficient: nothing ever scrolled the document
(the face sits ~600-3900px down), and even scrolled, `position:fixed` content was mapped onto taffy's
`Absolute` and anchored to its DOM parent, not the viewport (D55 Finding A). **Added:** (1) `layout::
find_fragment_top(fragments, id)` resolves an element `id` to its document-space padding-top edge (a new `id`
carrier on `LayoutNode`/`Fragment`, populated from `Element.attrs` in `box_tree::build_node`); `--dump-png
--scroll-to <id>` (gated on `--viewport-height` also being set — scrolling only means something inside a
fixed window) computes `scroll_y` from it and paints via the existing `raster::paint_at(.., -scroll_y)`
y-shift primitive (D54) instead of `paint`. An unresolvable id degrades to `scroll_y = 0.0` — no scroll,
never a panic. (2) `layout::block::emit` gained two read-only parameters, `viewport_origin`/`viewport_clip`
(computed once in `layout_tree_impl`, threaded unchanged through recursion): a `Fixed` child's `parent_origin`/
`clip` are swapped for the viewport's instead of its ancestor's at the one recursive call site that emits it,
so its `Fragment.rect`/`clip` land viewport-true regardless of scroll or DOM nesting depth. `Fragment.is_fixed`
(threaded as `is_fixed_ctx` so inline/replaced descendants of a fixed container inherit it too, since
`built_position` alone reports `Static` for those `Built` variants) gates `paint_at`'s y-shift on BOTH the
fragment's `rect` AND its `clip` — the clip half is the subtle bit: `Fixed`'s `clip` already holds the
UNSHIFTED viewport rect post-reparent, so shifting it the same way an ordinary fragment's clip shifts would
clip fixed content against a window that moved, silently swallowing it past a small `scroll_y`.
**Milestone A goal, explicitly:** the Acid2 smiley COMPOSES inside the 800x600 window (overlapping
face-colored regions near the top, pixel-measured per AGENTS.md) — this is NOT a byte-match of the WaSP
reference bitmap; that's a later milestone. New golden `goldens/acid2-scrolled.png`, gated by `accept.sh`'s
A5w (realizes A5t/D61's deferral).

**CHARTER RULING (controller's):** this is a BUGFIX to D55 Finding A's already-documented approximation
(`Fixed` anchored to its containing block, not the viewport) — not a new C2 dialect amendment. No new CSS
property, keyword, or element is introduced; `position:fixed`'s containing-block resolution was already
adopted under D55, this packet just corrects it and adds a browser-capability (scroll-to-fragment rendering,
same family as D63's own "reusable, also what the interactive browser wants" framing).

**`goldens/pos-fixed.png` re-bless — honest detail:** the fixed 40x40 box (`fixtures/pos-fixed.html`:
`position:fixed;top:0;right:0`) moves from `(752,8)` to `(744,0)`, NOT the CSS-ideal `(760,0)` D55's own
Finding A entry projected. The reparent makes Y viewport-correct (`top:0` → `y=0`, was `y=8` from the UA
body margin). X is `744`, not `760`: `right`'s offset resolves against the containing block's WIDTH, and this
packet reparents only the paint ORIGIN a `Fixed` box's `layout.location` was computed against, not the WIDTH
taffy used to resolve the opposite-side (`right`/`bottom`) inset — that width is still `.picture`'s (or
whatever DOM ancestor's) content width, not the true viewport width. **Documented limitation, not a
regression:** right/bottom-anchored `Fixed` elements are viewport-anchored in position-origin but still size
their inset offset against the old containing block. Follow-up: resolve `Fixed`'s box fully against the
initial containing block (position AND the insets' sizing basis), not just position. Acid2's own scalp uses
`top`/`left` (both fully corrected by this packet) — the smiley is unaffected by this gap.
`goldens/httpforever.light.png`/`.dark.png` are expected unchanged (`.switcher`'s DOM parent already sits at
the viewport origin, per D55/D63's own ground-truthing) — verify in CI, don't assume.

**Test-infra notes (incidental, worth recording so they don't look like scope creep later):**
`.cargo/config.toml` now sets `[env] RUST_MIN_STACK = "16777216"` (16 MiB) — the `id` field added to
`LayoutNode` grew `build_node_inner`'s per-frame size just enough that the `deeply_nested_*` DEPTH_CAP probes
(which intentionally build DOMs far past the cap, in unoptimized debug test builds) sat right at libtest's
default ~2 MB per-test-thread stack margin; DEPTH_CAP still fires correctly, this only widens the TEST
threads so frame-size marginality can't masquerade as a cap failure. Release builds ignore it; production is
unaffected. Separately, the `main.rs` `--scroll-to` integration tests now write their synthetic HTML fixture
to a unique `std::env::temp_dir()` subdirectory per call (`stele-scroll-to-<pid>-<seq>`) instead of a shared
fixed path — parallel `cargo test` threads were racing a write/read on the same file.

**Revisit trigger:** a fixture that needs a `Fixed` element's SIZE (not just position) resolved against the
true viewport (D55's own Finding B is adjacent — an auto-width positioned flex container collapsing — this is
the sibling gap for explicit `right`/`bottom`-anchored sizing).

## Rendering — <object> nested fallback (Acid2 Packet 6)

## Layout — fixed-viewport render mode

### D63 -- opt-in fixed-viewport render (clamp root height; overflow:hidden clips) — and why it alone doesn't compose the Acid2 smiley
The headless renderer lays the document root out at CONTENT height by default (`layout`), which is right for a
full-page screenshot but wrong for a windowed render: a page with `html{overflow:hidden}` positioning content
into a fixed window (e.g. Acid2) sprawls instead of clipping. **Added** an OPT-IN `layout_viewport` (block.rs:
clamp the root's taffy height to the viewport, symmetric to the existing width clamp; P5's `overflow:hidden`
emit-clip then clips descendants to the window) + a `--viewport-height N` CLI flag on `--dump-png` (sizes the
PNG canvas to N too). Default `layout`/`--dump-png` is UNCHANGED (byte-identical — every existing golden
untouched). Verified by `viewport-clip.png` (a 400px red + 400px blue doc, `html{overflow:hidden}`, rendered
at `--viewport-height 120` → an 800x120 PNG: red clipped to 200x120, blue entirely clipped away).
**Honest Acid2 finding (updates D61):** rendering `acid2.html` at `--viewport-height 600` DOES clamp+clip to
800x600 — but the face still does NOT compose: the clipped viewport shows ONLY Acid2's intro text
("Standards compliant? ..."); the red/yellow/green face palette is absent because Acid2's absolutely-
positioned face elements resolve BELOW the 600px viewport in our engine (they get clipped away) rather than
overlaying the top. So the fixed-viewport clamp is necessary but NOT sufficient for the smiley — the remaining
gap is POSITIONING FIDELITY (correct containing-block resolution for Acid2's face structure + the D55
Finding-A fixed-anchoring deferral), an Acid2-specific layout layer beyond this render-mode packet. Still no
false smiley golden, no false pass (charter s4). The fixed-viewport mode ships as the genuine, reusable
feature it is (a windowed render — also what the browser chrome's viewport wants); the smiley waits on
positioning fidelity.

## Interactive shell — browser chrome (address bar / back / throbber / status)

### D62 -- the --x11 shell wears a self-drawn chrome; pure layout+draw goldened, interaction manual
The interactive `--x11` window gained a minimal browser chrome. **Design:** a pure `backend::chrome` module --
`layout(win_w,win_h) -> ChromeLayout{ top, back, address, throbber, viewport, status }` (viewport = window
minus a 28px top bar + 18px status bar) and `draw(surface, layout, state)` -- draws the bars, the back button,
the current URL in the address field (clipped via the P5 surface scissor so a long URL can't spill), a
throbber, and the status line, all with the existing `Surface` primitives (no toolkit, disc-doctrine). **Why
pure:** the `--x11` event loop is manual-verify-only (no CI), so everything testable lives in `layout`/`draw`
(unit-tested) and a headless `--dump-png --chrome` SCREENSHOT mode renders a page inside the chrome to a PNG,
pixel-goldened in CI (`goldens/chrome-basic.png`, HOST build only via accept.sh's `--tty-only` -- unlike the
document renderer, the chrome's text metrics still carry a float op the i486/x87 cross-build toolchain rounds a
pixel differently, so the golden isn't byte-stable across build targets; the chrome is a host feature anyway
[`--x11`/`--dump-png --chrome` run on the operator's machine, not the i486 floppy], so a host golden is the
meaningful check, same spirit as A1/A4 being i486-only -- full target-determinism + a cross-build golden is a
follow-up). Only click-routing, history, throbber animation, and status
live in `run_x11` (manual). **This is a C5 (chair / interactive shell) feature, NOT a C2 dialect amendment.**
`History` gained `can_go_back()`; the back button pops it and reloads; viewport clicks hit-test in document
coords offset by the top bar + scroll. **Trade-off:** with the chrome bars framing a narrower viewport, the old
whole-window `CopyArea` scroll optimization (which assumed the doc filled the window) no longer applies -- scroll
now does a full viewport-band redraw (`vh` rows + two cheap bars, still O(viewport), not O(document));
`scroll_blit`/`ScrollBlit` stay as tested-but-unwired pure logic for a future viewport-confined version.
**Out of scope (this MVP):** editable address bar / typing a URL (display-only now), forward button, tabs,
reload, true throbber animation timing, scrollbar chrome.

## Acid2 — assembly + KILL-test status (Acid2 Packet 7)

### D61 -- Acid2 assembles and exercises every feature; the compact smiley awaits a fixed-viewport render
`fixtures/acid2.html` (the canonical WaSP test, from acid2.acidtests.org; one offline adaptation -- the
middle nested-object's external `http://www.damowmow.com/404/`, which always falls back to the inner eyes
`data:` PNG, becomes a local-missing `data="404"` for deterministic no-network CI) now renders through the
engine. **It exercises every P1-P6 mechanism it uses** -- position x7 (P1), z-index x2 (P2), :before/:after x4
(P3), 8 `data:` URIs (P4), overflow + max-width (P5), the nested `<object>` eyes cascade x3 (P6) -- and the
face palette (red/black/blue/yellow/navy) all renders. **But it does NOT compose the compact reference
smiley.** Root cause, diagnosed honestly (not rubber-stamped -- render pixel-measured + viewed): the headless
`--dump-png` renderer lays the root out at CONTENT height (`block.rs`: "height is always content-derived...
no fixed viewport clamp"), so Acid2 renders 800x3960 -- the absolutely-positioned face parts sprawl down a
tall document instead of being clipped by `html{overflow:hidden}` into an 800x600 window and overlaid into a
face. **This is a BROWSER-level gap, not a dialect gap:** the missing piece is a fixed-viewport render mode
(clamp the root height to the window; P5's `overflow:hidden` clip then composes the face), plus the
already-recorded positioning-fidelity deferrals (D55 Finding A: `fixed` anchors to the body box, not the
viewport). **Decision:** do NOT bless a false "smiley" golden and do NOT claim a pass (charter §4). The
seven-packet DIALECT program is complete; the KILL-test pass is deferred to a fixed-viewport windowed render
-- the natural home of which is the interactive browser view (the windowed chrome). `acid2.html` ships as a
fixture and is smoke-checked in CI (renders to a non-empty PNG without crashing on the full 14 KB input);
the pixel golden waits until the fixed-viewport render lands. **Revisit trigger:** when a windowed/fixed-
viewport render exists, re-render Acid2 in it, pixel-verify the face against the WaSP reference, and only then
bless the smiley golden + wire the A5 gate.

### D60 -- <object> renders its decoded data image, else its (nested) fallback children
Acid2 builds parts of the face from nested `<object>`s. **Realization:** `<object>` was already NOT in
`box_tree::is_replaced`, so it already rendered its children (the fallback) -- only the PRIMARY representation
was missing. **Design:** `images::walk` now fetches+decodes `<object data>` with the same resolve/dedup/budget/
decode pipeline as `<img src>`, keyed by the object's `NodeId` (present only on a successful image decode); and
`box_tree::build_node` gains an `<object>` branch -- if the map holds a decoded image for this object, render it
as a `Replaced` box with EMPTY children (primary representation wins, fallback suppressed); otherwise fall
through to the normal element path, which builds the children (the fallback). **Nesting is automatic:** a
fallback child that is itself an `<object>` goes through the same path, so the cascade resolves to the
innermost renderable representation -- verified by `object-nested` (outer `data:` isn't an image -> renders its
child object -> the child's `data:` PNG resolves -> shows it). No `type`/`classid` negotiation (decode-or-
fallback); reuses the P4/image pipeline (no new dependency). Golden-safe: a document with no `<object>` is
unchanged, and an `<object>` whose `data` doesn't resolve renders its children exactly as before. **Out of
scope:** `<object>` as a nested HTML browsing context (a `data` HTML document falls back, not renders);
`<param>`/`<embed>`/applets.

## Layout — box constraints (Acid2 Packet 5)

### D59 -- min/max via taffy; overflow:hidden via a per-fragment clip rect; background-position deferred
Acid2 needs `min/max-width/height` (x7), `overflow:hidden` (x3), and `background-position`. **min/max:** pure
taffy plumbing -- four `Dimension` fields mapped onto taffy's native `min_size`/`max_size` in `base_style`
(`map_dimension`, same as `width`/`height`); taffy does the clamp. Defaults (`min:auto`/`max:none`) map to
taffy's no-constraint, so a document not using them is byte-identical. **overflow:hidden:** the fragment stream
is FLAT (no paint tree), so clipping is stamped at `emit` time -- `Fragment` gains a `clip: Option<Rect>`, and
when a container is `overflow:hidden`, `emit` intersects the ambient clip with the container's border box and
stamps every descendant fragment (not the container's own box). The painter sets the surface clip per fragment;
`MemSurface` (the sole `Surface` impl) checks it in `put_pixel` -- the choke point every draw op (`fill_rect`,
`blit`, `draw_text`) already routes through -- so one check clips all of them. `scroll`/`auto`/`clip` render as
`hidden` for the static paint; the tty backend ignores clip (default no-op `set_clip`). Verified: `bc-minmax`
(80/100-px clamps) and `bc-overflow` (a 200x200 child clipped to exactly 60x60). **Deferred (revisit at P7 if
the Acid2 face needs it):** `background-position` -- lowest Acid2 value and, because our backgrounds always
tile (no `background-repeat:no-repeat` support), it would only shift the tile phase, not place a single image;
also deferred: `overflow:hidden` INSIDE a `<td>` (table-cell subfragments get the ambient clip, not a nested
one -- wrong coordinate space), `overflow:hidden` declared directly on a `<table>` ELEMENT (the `Built::Table`
emit arm does not compute a child clip -- only `Built::Container` boxes clip their descendants; a table's own
cells are not clipped by the table's own overflow), and independent `overflow-x`/`-y` (one clip field). None
are exercised by Acid2.

## Networking — data: URI scheme (Acid2 Packet 4)

### D58 -- data: served as one fetch::fetch arm with in-repo base64/percent decoders
Acid2 embeds images via `url(data:...)`. **Options:** (a) add a base64 crate; (b) a bespoke in-repo decoder.
**Choice: (b)** -- the 1.44 MB floppy forbids a dependency for ~60 lines of decoder. `src/fetch/data.rs`
parses `data:[<mediatype>][;base64],<data>` straight from `Url::as_str()` (the opaque data: content survives
verbatim -- the generic path-splitter is bypassed), decodes base64 (whitespace-skipping, `=`-terminated,
total -- invalid alphabet => `Err`) or percent-encoding, and returns a `Response { 200, content-type header,
body }` that the existing `img::decode_bytes` consumes. Wired as one `"data" =>` arm in `fetch::fetch`'s scheme
match -- every driver-level fetch (images, and CSS `url(data:)` if it routes through fetch) gets it at once.
**Totality:** a malformed data: URL (no comma, not `data:`, bad base64) returns `FetchError::Protocol`, never
panics. Golden-safe: a document with no data: URL is unaffected. **Deferred:** charset transcoding of `text/*`
data (bytes passed through as-is); mediatype-parameter parsing beyond `;base64` + charset default.

## Style — generated content (::before/::after, Acid2 Packet 3)

### D57 — generated content via a second `cascade_pseudo` walk + box-tree synthesis
Acid2 builds parts of the face from `::before`/`::after` generated content; both the pseudo-elements and the
`content` property were absent (selectors parsed to `supported = false`). **Options:** (a) a separate
generated-box tree / bespoke pass; (b) plumb it through the existing style→box-tree pipeline. **Choice: (b).**
`::before`/`::after` become a `Selector.pseudo_element` tag (kept off the element's own cascade via a filter
in `fold_matching_declarations`); `content` (`normal|none|<string>|url()`) becomes a computed field; a second
walk `cascade::cascade_pseudo` produces each element's `before`/`after` `ComputedStyle` (inheriting from the
element), kept only when `content.generates_box()`; `box_tree` synthesizes a `Container(+Text)` child,
prepended/appended, via a new `build_box_tree_with_pseudo` (the 3-arg `build_box_tree` stays a wrapper so its
~120 test call sites are untouched). Generated boxes reuse the normal `base_style`/`emit` path, so P1
positioning and P2 z-index apply to them for free. **Why:** minimal new surface, no new dependency, and the
box-tree seam is exactly where a generated box must live to lay out/paint like a real one.
**Key points / rulings:**
  - `content:""` (empty string) STILL generates a box (full box model, no text) — distinct from `none`; this
    is the Acid2/httpforever colored-rectangle pattern.
  - **CSS 2.1 §9.7 blockification** (`cascade::resolve`): an inline box (the default `display` for
    `::before`/`::after`) that is `position:absolute`/`fixed` computes `display` to `block`, so it honors
    width/height. Without this an empty absolutely-positioned generated box never rendered. Scoped to
    absolute/fixed (not float) — Acid2-sufficient and golden-safe (no existing fixture absolutely-positions
    an inline element).
**Simplifications / deferrals (revisit triggers — do not build speculatively):**
  - `cascade_pseudo` resolves pseudo styles with `Env::default()`, so `var()` inside a `::before`/`::after`
    rule is unresolved (falls back to initial). Consequence: httpforever's `.hero::before/::after` motif
    (a `var()`-based background) stays transparent — httpforever's golden is unchanged by this packet. Thread
    the element's custom-property `Env` into `cascade_pseudo` if a fixture needs `var()` in generated content.
  - `content: url()` is PARSED but the generated image is NOT rendered (images are keyed by `NodeId`;
    generated boxes have none). Add a `(NodeId, PseudoElement)`-keyed fetch/decode path only if Acid2's
    generated content uses `url()` (verify at P7). Acid2/httpforever use strings/empty boxes.
  - Only `::before`/`::after` (not `::first-line`/`::first-letter`/`::marker`); no `counter()`/`attr()`/quotes.
  - Generated content synthesizes only for ordinary block/inline container elements. Elements built by a
    specialized box-tree arm — `<a href>`, `<form>`, `<details>`/`<summary>`, `<ul>`/`<ol>` containers, and
    replaced elements (`<img>`, form controls) — do not synthesize their OWN `::before`/`::after` yet (their
    normal descendants still do). Not exercised by Acid2 (its generated content is on plain `div`s); broaden
    per-arm only if a fixture needs it.

## Layout — CSS stacking / z-index (Acid2 Packet 2)

### D56 — z-index refines P1's `emit` paint partition (not a separate stacking-context tree)
Acid2's face layers overlap and must composite in CSS 2.1 order; `z-index` was
absent. **Options:** (a) build a real stacking-context tree (collect contexts,
sort, paint recursively as a separate pass); (b) refine P1's existing `emit`
child-partition into the full CSS 2.1 Appendix-E order, bucketing/sorting
POSITIONED siblings by z-index at each container level. **Choice: (b)** — a new
`ZIndex { Auto, Layer(i32) }` computed field (parsed/cascaded like `position`,
non-inherited, total) plus a five-pass emit order per container:
`[own box][negative-z, most-negative first][static in-flow][z-auto/0, source
order][positive-z, least-positive first]`, positioned children stable-sorted by
z-index (`ZIndex::layer()`, `Auto`==0). **Why:** `emit` already emits each
child's whole subtree contiguously (atomic) and recurses, so per-container
z-index ordering of positioned siblings *is* a taffy-native approximation of
nested stacking contexts — no second tree, no new dependency, ~+? KB. z-index
affects only positioned elements (a static box's z-index has no effect). **Golden
safety:** with no `z-index` declared every child is layer 0 → the negative/
positive passes are empty and passes 3+4 reproduce P1's `[static][positioned]`
byte-for-byte, so no existing golden moves. **Verified** (pixel-measured
micro-fixtures): `z-order` (z:2 paints over z:1 despite source order), `z-tie`
(equal z:5 → tree-order tie-break, stable sort), `z-negative` (z:-1 paints over
the container background but behind in-flow text — Appendix-E step 2 < 3).
**Simplification / revisit triggers (do not build speculatively):**
  - `z-index: auto` ≡ `0` for sibling paint order; the distinction that `Layer(n)`
    establishes a stacking context while `Auto` does not is not modeled. The flat
    per-container model orders SIBLING positioned boxes (Acid2's z-index×2
    pattern, verified). If a later fixture needs a `z-index: auto` element's
    positioned descendant to escape into its grandparent's stacking context
    (skip-level context), record a FINDING and hoist that subtree to its true
    stacking parent — only then.
  - CSS3 stacking-context triggers (`opacity`/`transform`/`filter`) are out of
    scope — Acid2 is CSS 2.1; only positioned + `z-index` establish contexts here.

## Layout — CSS positioning (Acid2 Packet 1)

### D55 — positioning rides taffy's native `Position`/`inset`; bespoke CB/sizing correction only when Acid2 exposes it
Acid2 renders as an 800-px flow today because `position`/offsets are ignored;
Packet 1 makes them real. **Options:** (a) build a bespoke CSS 2.1 positioning
pass (nearest-positioned-ancestor containing-block resolution, out-of-flow
sizing, paint order) from scratch; (b) plumb `position`/`top/right/bottom/left`
onto taffy 0.13's native `Position::{Relative,Absolute}` + `Style.inset`,
mapping `Static`→`Relative`(auto insets), `Relative`→`Relative`(+insets),
`Absolute`/`Fixed`→`Absolute`(+insets), and add bespoke correction ONLY where a
fixture proves taffy diverges. **Choice: (b)** — taffy-native, Acid2-sufficient,
YAGNI (the test defines the dialect's growth). **Why:** reuses the proven layout
substrate already driving block/flex/grid/tables; a `static` document maps to
taffy `Relative`+auto-insets == prior behavior, so no existing golden moves
except pages that actually use positioning. **Containing-block risk + result:**
CSS 2.1 resolves an absolute against its nearest *positioned* ancestor; taffy
against the direct parent. Acid2's dominant shape is a `relative` parent
wrapping `absolute` children (CB == direct parent) — verified correct by the
`pos-nested` golden (an absolute child lands against its relative parent, offset
below the leading flow content, NOT the viewport). **Paint order:** CSS 2.1
paints positioned boxes after in-flow siblings regardless of source order;
taffy's `emit` walked children in document order, so a positioned box declared
early painted under a later in-flow block (exposed by httpforever's `.switcher`).
Fixed with a stable two-pass partition in `emit` (static subtrees first, then
positioned) — CSS 2.1 painting steps 3–6 without z-index (true stacking contexts
= Packet 2). **Deferred (revisit triggers — do not build speculatively):**
  (A) `Fixed` anchors to its containing block (the body content box), not the
      viewport root — off by the UA 8px body margin (`pos-fixed` lands at 752,8
      not 760,0). Harmless with no scroll in the static render; add a root-CB
      reparent/correction when Acid2 (assembled in Packet 7) or a real page needs
      viewport-true fixed anchoring.
  (B) An auto-width absolutely/fixed-positioned flex container of replaced
      controls collapses to zero size (httpforever's `.switcher`, an SVG-icon
      theme toggle, vanishes; explicitly-sized positioned boxes like `pos-fixed`
      work). Auto-sized positioned containers are out of Packet 1 scope; add
      shrink-to-fit sizing when Acid2 or a later packet needs it. (Operator-
      approved bless-forward of the flow-correct httpforever render, 2026-08-19.)

## Rendering — X11 viewport-band painting (O(viewport) RAM, T5)

### D54 — `paint_viewport_band` paints the FULL fragment sequence at a y-offset, not a culled sub-slice
`paint_viewport_band` first culled fragments to the visible band and painted
that sub-slice directly, but that reset `raster::paint`'s stateful
cross-fragment gap-synthesis (`synthesize_gap_rect`) at band boundaries →
pixel divergence from the old whole-doc-then-crop baseline. **Options:** (a)
cull fragments to the visible band + paint the sub-slice (O(viewport) CPU,
but resets raster's cross-fragment gap-synthesis state at band seams →
pixel divergence); (b) paint the FULL fragment sequence at a y-offset via a
new `raster::paint_at(fragments, …, y_offset)`, relying on `MemSurface`
write-clipping for the RAM bound (pixel-identical to whole-doc-then-crop;
still O(viewport) RAM). **Choice: (b).** `raster::paint` now delegates to
`paint_at(…, 0.0)` — a no-op transform, byte-identical output, so the A5
goldens are unchanged. **Why:** correctness — raster's gap-synthesis is
stateful across the fragment sequence; a culled sub-slice diverges at band
boundaries. Full-sequence + offset + `MemSurface` clipping preserves both
pixel-identity and O(viewport) RAM. **Trade-off / revisit:** full-sequence
painting is O(document) CPU per frame (notably `effective_background`'s
backward scan per text fragment). Judged acceptable for real fragment
counts, but if tall-document (68k.news-scale) scroll feels janky on the
operator's WSLg/486 testimonial, add an off-band skip to `paint_at` that
still threads the gap-synthesis state for off-surface fragments but skips
their draw + `effective_background` — reducing per-frame cost toward
O(viewport) while keeping pixel-identity.

## Networking — HTTPS transport

### D53 — HTTPS transport: delegated `openssl s_client`, not embedded TLS
The charter said "TLS: none in v1" and left direct-TLS (rustls/embedded-tls)
as a later optional feature — a third path it didn't foresee. **Options:**
(a) embed a Rust TLS stack (rustls/embedded-tls); (b) proxy-only
(monolith-surf terminates TLS, Stele stays http-only); (c) delegate to the
user's system `openssl s_client`, exec'd as a child, plaintext over pipes.
**Choice: (c)** — https is served by spawning `openssl s_client -quiet
-no_ign_eof -connect H:443 -servername H -verify_return_error
-verify_hostname H -CAfile <ca>` and framing HTTP/1.1 over its stdio,
reusing the PR-1 `ByteStream` seam. **Why:** the floppy budget and the
covenant both — embedding TLS adds hundreds of KB of cryptography to audit
and age inside a 1.44 MB binary; (c) adds zero crypto bytes, since the
security-critical code is the user's own, already-patched openssl.
Verification is mandatory (`-verify_return_error`/`-verify_hostname`) and
fail-closed: a missing binary or flag makes https UNAVAILABLE with a
legible error, never a silent unverified connection. `-quiet` and
`-no_ign_eof` are correctness (interactive-mode `Q`-close trap; stdin-EOF
propagation) and are pinned by tests. Revisit: a no_std TLS stack that fits
the floppy budget lands, OR we must run where no system openssl exists
(then proxy-only, option b, is the fallback — not embedding).

## M5 — External `<link>` CSS

### D35 — external stylesheets fetched driver-level, unified doc order with `<style>`
`<link rel=stylesheet>` was ignored. **Choice:** a new driver-level
`stylesheets::collect_all_author_sheets` (not `style::author`, mirroring
`images.rs`, since it does I/O) does ONE document-order DOM walk emitting both
`<link>` (fetched) and `<style>` sheets interleaved — so cascade source order
is correct across the two. Fetches against the doc's post-redirect `final_url`;
`rel` case-insensitive multi-token; `<link media>` = whole-sheet viewport gate
(distinct from in-CSS `@media`); `MAX_LINKS=32`; any failure skips that sheet;
`@import` inside a fetched sheet stays ignored (no HTML recursion, no cycle).
Applies on BOTH tty and png paths (author CSS affects `display` etc.). Frames
resolve `<link>` against their own frame url. Revisit: `--stats` still counts
only `<style>`-sourced ignored declarations (documented undercount); `@import`;
`rel="alternate stylesheet"` treated as a plain stylesheet (simplification).

## Backend — X11 client (hand-rolled)

### D52 — X11 scrolls via server-side CopyArea + strip PutImage
Scroll no longer re-sends the whole window. `scroll_blit(old, new, win_h)` yields
either `Full` (|delta| >= win_h) or a `Partial` plan: `CopyArea` shifts the
retained rows inside the window (server-side, no pixel transfer) and a single
`PutImage` (via `put_image_at`'s `dst_y_base`) paints only the newly-exposed
strip. ~12-13x less wire+convert per line-scroll on a 486. Full redraw still
covers Expose/resize/reload/nav. SetInputFocus moved to the first Expose (was
BadMatch when sent before the window was viewable).

### D51 — X11 backend is a hand-rolled pure-Rust core-protocol client, no deps
`stele --x11 <url>` speaks the X11 wire protocol directly (`backend/x11.rs`) over
a unix socket — no libX11/xcb FFI, no x11rb, no new dependency, no unsafe. Chosen
over x11rb (~0.2-0.6MB binary + a vendored crate) and libX11-FFI (unsafe + C
cross-link) to keep the from-scratch/all-static/zero-unsafe charter; the
bitmap-only target server means only a tiny core-protocol subset is needed
(Stele self-renders every pixel into its own Surface and blits via PutImage, so
the server's no-font/no-freetype construction is irrelevant). Pure
encoders/parsers/hit-test are unit-tested; the socket + interactive loop
(`run_x11`) are manual-only, mirroring `run_browser`'s thin-I/O split. Reuses
`raster`/`Surface`, `fb.rs` pixel conversion, and the `browser.rs` model.
Follow-ups: text-field editing in the X loop, partial-damage repaint, resize
re-layout polish.

## Rendering — border-collapse + tty table grids

### D50 — border-collapse via shared-grid-line overlap geometry (not dedup)
`ComputedStyle.border_collapse` (freeze amendment, default Separate). Collapse is
triggered by CSS `border-collapse: collapse` or a bare `<table border>` (no
cellspacing; explicit cellspacing / `separate` overrides). **Geometry:** every
cell keeps its full 4 borders; in collapse the table solver/emit places adjacent
cells OVERLAPPING by one border-width so their shared borders coincide into a
single 1px line, with the edge cells' outer borders (and the table frame, if any,
based at its border-box origin) forming a complete outer frame; `border-spacing`
is forced to 0. Colspan/rowspan span the correct grid lines and clip interior
lines. **A first implementation that deduped cells to top+left borders was tried
and DELETED** — it doubled the frame on bordered tables and deleted the
right/bottom edges of frameless CSS-celled tables. **Verification:** orchestrator
pixel-analyzed both `table-border.png` and `kitchen-sink.png` to confirm every
line is 1px, the frame is closed on all four sides, and there are no column gaps.
The tty draws box-drawing grids for table cells (`<hr>`/non-table unchanged), and
a bare `<table border>` gets a 4px default cell padding so the tty separator has
a column. **Limitation:** uniform border width only — differing per-cell border
widths/styles still need real CSS border-conflict resolution (deferred).

## Layout — Table cellpadding/cellspacing

### D49 — cellspacing is a border-spacing freeze amendment; cellpadding rides padding
`ComputedStyle` gains `border_spacing_x/y` (freeze amendment; defaults 8.0/0.0 =
the old `block::BORDER_SPACING_X/Y` constants, so existing tables are
byte-identical). CSS `border-spacing` + the `cellspacing` attr feed it; the table
solver (which already supported spacing) reads it off the table's own style.
`cellpadding` stamps `padding` onto cells in box_tree (mirroring the `<table
border>` stamp; author CSS wins; stops at nested tables) — no cell measure/emit
change needed because taffy border-box + the universal padding mapping already
honor a cell's padding. border-spacing resolved non-inherited (only a table's own
value is consulted). **Open (D50-to-be):** `border-collapse: collapse` for merged
grid lines, and the oversized 8px default border-spacing (a tty-cell constant
bleeding into the pixel backend; real HTML default is 2px).

## Rendering — <table border>

### D48 — <table border=N> stamps table + cell borders in box_tree
Post-cascade (like the `float` align hint; `border` is not inherited): a
`<table border=N>` gets an `Npx` solid gray outer border, and each descendant
`<td>`/`<th>` a `1px` solid gray border, via a DEPTH_CAP-bounded subtree walk
that stops at nested tables (inner `border` attr governs inner cells). Gated so
author CSS wins per-box. Done in box_tree (not the cascade) because it needs the
table→cell tree relationship, which `ElementInfo`/the cascade don't carry.
Renders in pixel/fb; tty draws no 4-side borders (v0). Follow-ups (D49):
`cellpadding`/`cellspacing`.

## Style — Presentational attributes

### D47 — HTML presentational attributes fold into the cascade as a middle tier
`resolve_declarations` gained a three-tier precedence: **UA < presentational-hint
< author** (`tier: u8` replacing `is_author: bool`; inline `style=""` still
highest). `value::presentational_hints(tag, attrs)` maps `bgcolor`→background-color,
`<font color>`→color, `<font size>`→font-size (HTML4 1–7 scale + `±N`),
block `align=`→text-align, `<body text>`→color. **Why a cascade tier, not
post-cascade mutation** (the `apply_align_float_hint` style): inherited
properties (`color`) demand it — a `<font color>` inside an already-colored
ancestor must override the inherited value, which only works if the hint
participates in the cascade/inheritance rather than checking "is the computed
value still default?" after the fact. Hints correctly lose to author CSS + inline
style, beat UA. `<img align>` stays float-only (box_tree, unchanged). Frozen
types untouched. Deferred: `<body link/vlink/alink>`, `<table border>`,
cellpadding/cellspacing, `<td width/valign/nowrap>`, `<font face>`.

## Rendering — <hr> horizontal rule

### D46 — <hr> is a top-border rule; tty draws a rule only for a sole-top border
`<hr>` gets `border-top:1px solid #808080; height:0` in the UA sheet (new
`border-top` longhand parse + top-only cascade override). The pixel/fb backend
draws it via the existing per-edge border painter (no change). The tty backend
gains its FIRST border rendering: a `─` line across a box's top row — gated to
fire ONLY when the top is the box's sole solid border. **Why the gate:** the tty
has no vertical/bottom border support, so drawing a lone top `─` over a full
4-side-bordered table cell or flex box looks broken; restricting to sole-top
borders means only genuine rules/separators (`<hr>`, decorative `border-top`
divs) render, and full-bordered boxes stay clean in tty exactly as before.
**Rebless:** kitchen-sink (already contained an `<hr>`) — rule now visible + 1px
geometry shift; table/flex unchanged. Frozen types untouched. Bounded/total.

## Layout — text-align

### D45 — text-align applied in the inline engine; <center> maps to it
`inline.rs` offsets each finalized line by an alignment delta derived from the
containing block's inherited `text_align` (Center = half the free space, Right =
all of it, clamped ≥ 0, added on top of float-exclusion offset). UA sheet maps
the presentational `<center>` element to `text-align: center`. Justify is
treated as Left in v0. **Why:** real hand-authored/vintage pages center headers
and nav via `<center>`/`text-align` (68k.news); ignoring it rendered everything
flush-left. **Invariants:** `max_width` and line content-width are unchanged, so
shrink-to-fit and flex item sizing are unaffected; left-aligned content (the
default) is byte-identical. **Rebless:** flex-polite.png footer now centers
(the fixture always declared `text-align:center`; the golden had encoded the old
ignored behavior). Attribute form (`align="center"` on block elements) not yet
mapped — follow-up.

## Layout — Block-in-inline

### D44 — an inline box containing a block descendant is not folded into an IFC
`block.rs` gains `contains_block_descendant(n, depth)` (DEPTH_CAP-bounded);
`is_inline_ish` requires `display == Inline && !contains_block_descendant(n,0)`.
So a `display:inline` element (`<font>`, `<b>`, ...) that wraps a block
(`<ol>`, `<li>`, `<div>`, `<table>`) is translated as its own box instead of
being flattened into an inline formatting context — the normal container
partitioning then splits inline runs from block children (anonymous-block
behavior it already had for direct mixed children). **Why:** real vintage/hand
HTML nests block lists inside `<font>` (68k.news), and the old fold erased all
block structure → run-on text. **Scope/limits:** this is the pragmatic
block-in-inline resolution — the whole inline wrapper blockifies rather than
CSS's precise "split the inline into before/after fragments around the block";
visually equivalent for the common wrapper case. `Text`/`Replaced` never count
as block, preserving D14 inline-replaced (`<em><img></em>`). Depth-capped for
totality (degrades to `false` past DEPTH_CAP, same as `flatten_inline`).

## UI — Wrapped-link highlight

### D43 — highlight a focusable's actual per-line cells, not its bounding box
`Focusable` carries `cell_spans` (one cell-rect per contributing fragment);
`render_frame` paints the focus highlight over each span. `rect_cells` remains
the union, still used for `hit_test` and first-visible-focus ordering (a
bounding box is fine there — clicking anywhere in a wrapped link's box still
follows it). **Why:** unioning per-line fragments into one rectangle and
filling it lit up cells the link never occupied (the "whole paragraph selected"
report), especially once block-in-inline lists (D44) made links wrap many
lines. Internal to browser.rs; no frozen change.

## UI — Editable forms + responsive resize

### D41 — text-input editing lives in ViewState; submit overrides DOM values by NodeId
Focusing a plain `<input>` (`is_text_input_kind`: text/search/email/url/tel/
password/number + empty type; excludes submit/button/checkbox/radio/hidden/
select/textarea) routes keys to `apply_key_editing`. Edit buffers are kept in
`ViewState.fields` (focusable-idx → String) with a char-offset cursor, seeded
lazily from the DOM default value, persisted across focus moves, capped at 4096
chars. Submit reuses the existing `Command::Submit(Request)` +
`form::encode_www_form` path via a new `serialize_submit_with_overrides` that
swaps in typed buffers for edited fields (matched by `control_node` NodeId), so
a whole form submits what the user typed — not just the triggering field.
**Why in ViewState, not the DOM:** keeps `apply_key` pure/total and the DOM
immutable; the shell owns transient UI state. **Trade-offs (v0):** GET only
(POST path preserved, unused here); `select`/`textarea` non-editable; Enter
doesn't activate a named submit button (activator None) so that button's
name=value isn't included on the type-then-Enter path. Follow-ups.

### D42 — responsive resize via poll timeout + dirty-gated redraw (no signals)
`run_browser`'s `poll` uses a 250ms `Timespec` timeout instead of blocking
forever; the loop re-queries `tcgetwinsize` each tick and rebuilds page +
`clamp_scroll` only when the size changed, so a resize reflows within ~250ms
with no keypress — no `SIGWINCH` handler, no `unsafe` (the brief's constraint).
A `dirty` flag (set on real input or a detected resize) gates the clear+redraw,
so idle timeout ticks do NOT flicker or busy-spin. **Why polling not signals:**
signal handlers need `unsafe`/a self-pipe and fight the totality discipline; a
cheap 4×/sec ioctl poll is simpler and total. **Cost:** resize triggers a full
`load_page` (re-fetch) at the new width — acceptable since resize is rare;
re-layout-without-refetch is a follow-up. `clamp_scroll` is unit-tested; the
loop itself is the manually-pty-verified thin half.

## UI — tty readability (contrast)

### D40 — tty defers to the terminal theme by default and guarantees legibility
The tty backend no longer dumps raw CSS colors onto the terminal. `to_ansi`
routes each cell through `resolve_cell_colors(fg, bg)`:
- **No author background** (`bg.a==0`): emit terminal-default bg (49); emit
  terminal-default fg (39) for unset OR near-black/near-white foregrounds
  (they'd vanish on a same-theme terminal); pass through chromatic mid-tones.
- **Author background** (`bg.a!=0`): emit it, and force the foreground legible —
  keep the author fg only at WCAG contrast ≥ 4.5:1, else black/white by bg
  luminance.
**Why:** the web assumes a white canvas we don't have; honoring author text
colors verbatim produced black-on-black on dark terminals (unstyled pages,
errors, httpforever). This makes the browser default to the user's own terminal
theme (always readable) while defending against pages that specify illegible
color pairs — same "protect the user from unfriendly pages" stance as
`--no-bg-images` (D39). **Tradeoff:** luminance is non-gamma (as specified); it
over-forces contrast (safe — only costs author-gray fidelity, e.g. `#333` on
`#eee` snaps to black). Follow-up: gamma-corrected luminance with retuned
near-black/near-white thresholds so author grays pass through. Pixel/fb
backends are unaffected (they paint a real canvas). Regression guard: golden
`tty-color.ansi` asserts the emitted SGR, not just characters.

## UI — Background-image

### D39 — background-image tiled in pixel backends; one frozen field + side-map
`background-image: url(...)` + the `background` shorthand url now render.
**Freeze amendment:** one field, `ComputedStyle.background_image:
Option<Box<str>>` (raw url; not inherited — resolved like `background_color`).
The decoded image reaches the painter via a driver-level SIDE-MAP
(`bg_images::collect_bg_images -> HashMap<raw-url, Rc<RgbaImage>>`, mirroring
`images.rs`), NOT another fragment/LayoutNode amendment — `raster::paint` takes
a `bg_images` param (impl sig). **Bounded:** dedup by resolved url,
`MAX_BG_IMAGES=32` + the shared aggregate-byte budget; decode failure → falls
back to background-color. **Reasonable, not fussy:** repeat-only, top-left
origin, no `background-size`/`-position`/other `-repeat` variants (deferred);
tiling is a bespoke `put_pixel` loop clipped to the surface (a hostile box
can't blow up). **Pixel-only** (`--dump-png`/`--render-fb`); tty shows
background-color via ANSI, not images. **`--no-bg-images`** flag (default OFF =
on) skips the pre-pass → color-only render. Revisit: background-size/position,
non-repeat, bg-image in the fb-interactive shell.

## UI — Mouse (gpm + xterm)

### D38 — first-class mouse via bespoke gpm socket + xterm SGR
Mouse works on a bare Linux console (the 486 target, via **gpm**) and in
terminal emulators (xterm SGR). **gpm choice:** speak the protocol directly
over a `std` `UnixStream` to `/dev/gpmctl` — NO libgpm, no FFI, no `unsafe`
(charter "own the wire" ethos). Exact wire: `Gpm_Connect` 16B
(eventMask/defaultMask/minMod/maxMod u16 + pid/vc i32), `Gpm_Event` 28B
(buttons/modifiers u8, vc u16, dx/dy/x/y i16, type/clicks/margin i32, wdx/wdy
i16) — LE, size-checked. VC from `/proc/self/fd/0` (`/dev/ttyN`→N, else `0`
best-effort). **Auto-detect:** gpm if `/dev/gpmctl` connects, else enable xterm
SGR (`\e[?1000h\e[?1006h`), never both; restored on quit. **Behavior:** left
click → `hit_test`(viewport→page via scroll) → `enter_command` (follow/submit,
same as Enter); wheel = 3 lines; right/middle/release/move = no-op. rustix
`"event"` feature added for `poll(2)`; cross-builds + runs on i486 (CI). Pure
parsing/`apply_mouse` unit-tested; the socket+poll loop is manual (no gpm in
CI). Revisit: VC fallback if a real gpmd rejects `vc:0`; hover-highlight;
form-field editing.

## UI — Interactive shell (keyboard)

### D37 — the interactive terminal browser; rustix for raw mode
`stele <url>` (bare positional, no `--headless`) launches an interactive
terminal UI. **Split:** all logic is pure + unit-tested in `browser.rs`
(focusables, `hit_test`, key parsing, `apply_key`, scroll/focus/reveal,
history, `render_frame`); only `main::run_browser` (raw-mode enter/restore,
terminal size, the blocking read→draw loop) is manual (no tty in CI —
pty-verified). **Model:** arrows/PgUp-PgDn SCROLL (not element-nav);
Tab/Shift-Tab focus with wrap + auto-scroll-to-reveal; focus-on-load = first
visible focusable; Enter follows a link (`Url::resolve`) or submits a
submit/image control (`form::serialize_submit`, default values — text/checkbox
editing deferred); Backspace back (no forward stack, v0); F5/`r` reload;
`q`/Ctrl-C quit; yellow fixed highlight. **Dep:** `rustix` (charter substrate),
`default-features=false` + `["termios","std"]` — linux_raw backend, no `unsafe`
in our code; cross-compiles + runs on i486 (CI-verified). Raw mode clears
ICANON|ECHO|ISIG (Ctrl-C as a byte) but keeps OPOST. Restore runs on normal
quit; `panic=abort` skips it on a genuine panic, so the loop is written total.
Known edge: two adjacent links with identical `href` merge into one focusable;
Fragment carries no NodeId, so control→form resolution is a best-effort DOM
walk that degrades to no-op. Revisit: (c2) mouse; form-field editing.

## UI — Colored tty render

### D36 — TextGrid carries fg/bg; to_ansi() for color, to_text() unchanged
The interactive shell needs a colored terminal render, and `<body>`/region
backgrounds should show in tty (previously D17: `Box` painted nothing there).
**Choice:** `TextGrid`'s cell became `Cell { ch, fg, bg }` (pub(crate); default
fg black, bg transparent). `Box` fills `background_color` into its cells; text
sets `fg` from `style.color` and inherits the box `bg` (paint order draws Box
before its Text). A NEW `to_ansi()` emits 24-bit SGR, run-length-optimized (one
escape per color change, reset per line); the EXISTING `to_text()` is unchanged
(chars only) so every blessed tty golden stays byte-identical — color is purely
additive. Borders still unrendered in tty (deferred). Also: the CSS
`background` shorthand now yields `background_color` (first color-shaped token,
url()-contents skipped; no-color → unapplied per C2). Revisit: ASCII box-drawing
borders; the shell consumes `to_ansi`.

## UI — Interactive provenance

### D34 — Fragment/LayoutNode carry interactive provenance (link href, controls)
The interactive shell must know, per rendered region, if it's a link (and its
`href`) or a form control — without re-deriving from the DOM at paint time.
**Choice:** a freeze amendment adding `Interactive { Link{href} |
FormControl{kind,name,form_action} }` + an `interactive: Option<Interactive>`
field on both `Fragment` and `LayoutNode` (and, as a non-frozen carrier,
`inline::InlineRun`, since wrapped link text folds into one taffy leaf). Raw
unresolved `href` (resolution is the shell's job). Zero behavior change —
painters ignore it, all goldens byte-identical. Revisit: the shell reads
`Fragment.interactive` for hit-testing/highlight/follow/submit.

### D34b — parallel packets MUST use worktree isolation
Two subagents were dispatched into the SHARED working tree concurrently (this
amendment + `<link>` CSS); they raced on `src/layout/*` and `frames.rs`. Both
recovered (the second self-isolated into a git worktree), but the rule is now
explicit: **any parallel packet work uses `isolation: worktree`** so subagents
never share an editable tree. (They also both touched `frames.rs`, forcing a
serial merge + rebase.)

## M6 — List markers

### D33 — list-item markers synthesized in box_tree (ASCII bullets)
`<ul>/<ol>/<li>` had no markers. `box_tree` prepends a synthesized marker
`Text` per `<li>` (the details/form-placeholder stand-in convention), keyed on
the nearest `<ul>`/`<ol>` parent. **ASCII glyphs** (`* `/`o `/`# ` for
disc/circle/square, `N. ` decimal, base-26 alpha) — not Unicode `•`, because
the bitmap font is ASCII-only so a Unicode bullet would be a tofu box in the
PNG; ASCII keeps both PNG and tty outputs legible and per-variant-distinct.
`list-style-type: none` → no marker; `<ol start>` honored; nested lists count
per-list (restart at 1); `display:none` `<li>` doesn't consume an ordinal.
`lower/upper-roman` absent from the frozen `ListStyleType` enum (not deferred —
not in the dialect). Revisit: Unicode bullet glyphs if the font ever gains
non-ASCII coverage; roman numerals if the enum is amended.

## M6 — Hardening core

### D32 — kitchen-sink coverage, mutation fuzz, `<br>` via sentinel, A2 hard gate
Release hardening. `kitchen-sink.html` exercises the whole dialect in one page
(A5 coverage golden, blessed). A hand-rolled deterministic mutation fuzz
(`tests/fuzz_totality.rs`, seeded xorshift64*, ~4400 iters over HTML-mutation /
random-blob / random-CSS / image-decode) drives the full pipeline asserting no
panic — `cargo-fuzz` isn't in the image, so hand-rolled per brief §6. It found
exactly one bug (`<br>` a no-op) and nothing else. **`<br>` fix:** `box_tree`
rides a `LINE_BREAK_SENTINEL` (U+E000 PUA) inside the frozen `BoxContent::Text`,
recognized by `inline` as a forced break — avoids a freeze amendment; tradeoff:
literal U+E000 in real content misrenders as a break (cosmetic, never a panic);
a `BoxContent::LineBreak` amendment is the clean alternative. A2 (2MB size) is
now a hard gate (met with huge headroom, ~542KB). Known pre-existing gaps
(documented, not regressions): list-item markers unimplemented; `<pre>`
whitespace collapses. Revisit: list markers (next), the `<br>` sentinel→variant
if it ever bites, the A5 speed budget (brief defines A5 as <50M instrs/<150ms —
this packet's checks are coverage, not speed; speed instrumentation is a
separate M6 item).

## M5 — Dialect completeness

### D31 — details/summary collapse, noscript shown, entities verified, --stats
Curated-dialect finish, all in impl (no frozen-type change):
- **`<details>`**: `open` absent → collapsed, only the first direct-child
  `<summary>` built (rest dropped from the box tree, not just visually hidden);
  `open` present → expanded. No `<summary>` → synthesized `"Details"` label.
  Disclosure marker `> `/`v ` (ASCII, deterministic) glued as a synthetic
  leading Text box (same mechanism as form-control placeholders). Interactivity
  (click-toggle) is out of scope (no interactive shell).
- **`<noscript>`**: UA `display:block` (was accidentally-visible via the
  CSS-initial `inline`; now intentional). No-JS by construction → its content
  always renders.
- **entities**: all HTML 4.01 named + decimal + hex numeric decode correctly
  (no P1 bug); unknown passes through literally. Known frozen-layout gap: NBSP
  (U+00A0) decodes right but the inline tokenizer collapses it to a space
  (`char::is_whitespace` includes NBSP) — flagged for a later inline tweak, not
  forced in this packet's scope.
- **`--stats`**: stderr-only `N ignored declaration(s), N ignored at-rule(s),
  N media block(s)` aggregated across author sheets, computed in an independent
  fetch+parse pass so `dump_text`/`dump_png` stdout can never be perturbed.
  Surfaces charter C2 (ignore-unknown, but COUNT).
Revisit: cookie-jar file persistence (C6) still to wire (HTTP-only); the NBSP
inline behavior; details keyboard/click toggle when an interactive shell exists.

## M5 — @media

### D30 — @media evaluated in a viewport pre-pass (no frozen-signature change)
`@media` blocks were parsed-then-discarded (only `media_at_rules` counted).
**Choice:** the parser now STORES them (`Stylesheet.media_rules`: condition +
nested rules, sharing the global rule `order` counter), and a `flatten_media(
sheet, viewport)` pre-pass evaluates each query against the render viewport,
producing a media-free `Stylesheet` that `cascade` consumes unchanged — so the
frozen `parse`/`cascade` signatures stay put (`cascade` diff is literally
zero). Sharing one `order` counter across top-level and `@media`-body rules
makes a matching block cascade exactly as if written inline (later `@media`
beats earlier equal-specificity), no positional fixups. **Supported subset:**
media types `all`/`screen`, width features `(min-width|max-width|width: px)`,
`and`, comma=OR; `print`, `not`, unknown features/types, and malformed
conditions **fail closed** (never match), never panic. **Viewport width** per
render mode: tty `cols*8`, png 800, fb device width, frames per-region.
`min/max-height` out of scope (all modes lay out at content-driven unbounded
height). Revisit: `<link>` external CSS (still deferred), height/orientation
features, `!important`.

## M5 — flex-polite (flexbox pixel-green)

### D29 — flexbox renders to pixels; whitespace-only text is not a flex item
Flexbox already laid out (taffy `apply_flex`) but had never been styled +
rendered; `flex-polite.html` (a modern no-JS blog layout via an author
`<style>` block) proves it pixel-green. One real bug fixed: per CSS Flexbox §4,
a flex container child that is a `Text` node of only collapsible whitespace
(ubiquitous from source newlines/indentation between flex children) must NOT
generate an anonymous flex item — `translate_container_children`'s flex branch
was making one, doubling `gap`. Fixed with an `is_whitespace_only_text` skip
(only in the flex branch; block flow is unaffected). The golden test renders
through the REAL author-CSS pipeline (`collect_author_sheets` + `cascade(dom,
&sheets)`, matching `main::dump_png`), not the legacy hardcoded
`cascade(dom, &[])` helper — so flex CSS actually applies; a companion test
asserts flex is load-bearing. Revisit: meaningful (non-whitespace) text in a
flex container still correctly becomes an anonymous flex item.

## M5 — Author CSS

### D28 — author `<style>` + inline `style=` wired into the cascade
The render pipeline had always called `cascade(dom, &[])` and ignored inline
`style=`, so no page CSS applied. **Choices:** `<style>` blocks are collected
(`style::collect_author_sheets`, a new module, explicit-stack DOM walk) into
author `Stylesheet`s in document order and passed to the existing (frozen)
`cascade` signature; inline `style="..."` is modeled as a `Declarations`
overlay applied LAST in `visit` per element — the highest-precedence origin
(inline beats any non-`!important` author/UA rule regardless of selector
specificity), read straight off the `Element` so `cascade`'s signature stays
frozen. Reuses the already-total P2 parser (`parse_inline` is a thin
`parse_declaration_block` wrapper); malformed CSS is ignored (C2), never a
panic. **`<link rel=stylesheet>` external CSS is deferred** — it needs a fetch
pre-pass analogous to `images::collect_images`; noted for a follow-up.
Revisit-trigger: a fixture needs external stylesheets, `!important`, or
per-element ignored-declaration reporting (the `--stats` counter, M5).

## M4 — fbdev backend

### D27 — framebuffer via sysfs + file write (safe, std-only, no unsafe/deps)
The real hardware output path deliberately avoids `rustix`/ioctl/mmap (which
require `unsafe`). **Choice:** read fb geometry from **sysfs** text files
(`/sys/class/graphics/fb0/{virtual_size,bits_per_pixel,stride}`) and write
pixels to `/dev/fb0` via a plain `std::fs::File` — no `unsafe`, no new deps,
one syscall-per-file instead of an ioctl (irrelevant for a one-shot renderer).
A pure `convert_to_fb_bytes` (mem-Surface RGBA8 → fb layout) is the testable
core: **32bpp = BGRX8888** little-endian (`[B,G,R,X]`, X=0, no device alpha),
**16bpp = RGB565** little-endian, other bpp → `Err`. Totality: `height*stride`
computed in `u64` and range-checked into `usize` (`GeometryTooLarge` guards the
32-bit i486 target); columns clipped by `stride/bpp` so writes can't overflow a
row; a surface larger than the fb clips, smaller leaves the rest black
(one-shot, no prior frame); absent/garbage `/dev/fb0`/sysfs → clean `Err`, never
a panic (this error path is what CI actually exercises, since no framebuffer
exists on the runner). Default width fallback `1024` when sysfs is unreadable.
Revisit: exact RGB bitfield offsets would need `FBIOGET_VSCREENINFO` (ioctl) —
if a device with a non-standard channel layout ever matters, add it then
(would introduce localized `unsafe`); the standard 16/32bpp assumption covers
vesafb/simplefb/efifb, i.e. essentially all real fbcon setups.

## M4 — Floats + inline images

### D26 — bespoke float layout + inline replaced atoms (closes D14)
Taffy has no floats, so `img align=left`/`right` and inline `<img>` are
hand-rolled in the inline engine (charter §158). Choices:
- **`<img align>` → `float` presentational hint** in box_tree, applied only
  when the cascaded `float` is still `None` (author CSS wins); `left`/`right`
  only (`top/middle/bottom` are vertical-align, ignored).
- **Inline replaced atom:** a non-floated `Replaced` occupies its intrinsic
  size on the line and wraps like an unbreakable word (baseline convention:
  ascent=height, descent=0). Closes D14's "grandchild `Replaced` dropped".
- **Float model (scoped):** a floated `Replaced` is placed at the block's
  left/right edge at the IFC top (y=0, NOT the true source line-y — a
  documented simplification good for the `<p><img align=left>text…</p>` shape);
  same-side floats stack, oversized floats clamp to full width; `layout_runs`
  excludes `[float.y, float.y+h)` from overlapping lines (offset + shortened for
  left, shortened for right) so text wraps, returning to full width below.
  **Cross-block float continuation is deferred**, and `clear` is a no-op in
  this scope (floats never escape their own IFC). Revisit at a later CSS pass
  if a fixture needs multi-block floats / real `clear`.
- **Totality:** the line-breaker is a single bounded `for` over finite clusters
  (no `while`/retry → structurally no float-spin hang); `MAX_FLOATS=256`,
  `MAX_DIM=1e6` clamp every dimension (width AND the atom paint height — the
  latter added as defense-in-depth so nothing downstream inherits an unclamped
  value even though frozen `blit` already clips).

## M4 — Images

### D25 — image pipeline: Replaced carries the decoded image; bounded fetch/decode
`<img>` rendering wires the P4 decoders into the render path. Choices:
- **Freeze amendment:** `BoxContent::Replaced` gains `image: Option<Rc<RgbaImage>>`
  — the seam so a decoded image reaches the frozen `FragmentKind::Image`. `Rc`
  (single-threaded) so `LayoutNode` clones during layout don't copy pixel
  buffers; `block::emit` clones the inner `RgbaImage` once into the fragment
  (forced by the frozen by-value `Image { image }`). `None` → placeholder, no
  behavior change (`basic.png` byte-identical).
- **Driver-level pre-pass with I/O:** `images::collect_images(dom, final_url)`
  fetches+decodes each `<img src>` (frame 0 of animated GIF) — decode gated to
  the `--dump-png` path (tty passes an empty map, no fetch). Base is the
  document's FINAL (post-redirect) URL, not the request URL.
- **Bounded against image bombs:** `MAX_IMAGES=256` (count) + dedup decodes by
  resolved URL (repeated `src` decodes once, shared `Rc`) + `MAX_TOTAL_IMAGE_BYTES
  =256MiB` aggregate-resident budget (halt decoding past it → placeholders).
  Together these bound both the same-src-×N and distinct-huge-images attacks
  (the P4 `MAX_DECODE_PIXELS` bounds each single decode). Every fetch/decode
  failure → skip → placeholder, never a panic. `blit` is fully clipped (i64
  edge math, bounds-checked source reads, zero-size guards). Revisit: animated
  GIF ticking (interactive), image caching across documents, real image-button
  coordinates — all later.

## M4 — Pixel foundation

### D24 — embedded PD bitmap font; raster painter; bounded pixel paths
The fb-render path (P5/P9 glyph-raster deferral coming due). Choices:
- **Font:** embedded `font8x8_basic` (128 ASCII glyphs, **public domain**,
  from github.com/dhepper/font8x8) as a compiled-in atlas — the brief's "embed
  one bitmap-friendly font" over shipping a TTF. 8×8 glyphs drawn
  baseline-aligned within the 16px `vga_8x16` line box; non-ASCII → a tofu
  fallback box (never a panic). License noted in REPORT.md. Revisit: a fixture
  needs Latin-1/box-drawing beyond ASCII → embed a fuller PD page.
- **Pixel paths are bounded** (`panic=abort` + hostile input): `draw_glyph`
  clamps one glyph to `MAX_GLYPH_PX=1024` per axis AND early-returns O(1) when
  the glyph's screen bbox doesn't intersect the surface (else a long document
  at a large `font-size` is `O(chars·1024²)` wasted work on off-screen glyphs).
  `--dump-png` fixes width at 800px and clamps height to `MAX_PNG_HEIGHT=20_000`
  (64MB surface ceiling — the `tty::MAX_GRID_ROWS` analog). All raster
  coordinates clamped to ±1e6 before reaching the `Surface`.
- **Golden discipline for PIXELS:** PNG goldens can't be eyeballed by a
  text-only reviewer, so the ORCHESTRATOR views the rendered PNG and
  countersigns it visually; the golden test decodes both PNGs and compares RGBA
  arrays (robust to encoder metadata), not raw bytes. `MemSurface::blit` stays
  `todo!()` until the images packet (never called for image-free fixtures).

## M3 — Frames

### D23 — framesets as a driver-level recursive render; bounded against frame bombs
`<frameset>` support lives ABOVE the single-document pipeline (`src/frames.rs` +
main.rs routing), reusing `layout()`/`tty::render` per frame — no frozen-type
change. Choices:
- **`<frame>` is void.** Added `"frame"` to the parser's `VOID_ELEMENTS`
  (implementation, not frozen `ast.rs`): real 1996 framesets write
  `<frame src=x>` with no end tag, and without this they mis-nest into a
  single cell. `<frameset>` stays a container.
- **Track sizing:** fixed-px tracks first, then percentages of the remainder,
  then star (`*`/`2*`) split the rest by weight; absent attr = one 100% track;
  malformed → `1*`. Cell units reuse the tty 8×16 cell. Column width is
  load-bearing (bounds wrapping); a frame taller than its row track CLIPS at
  the boundary (faithful to a frame's fixed scrollable viewport), rather than
  growing the row.
- **Incremental compositing:** the viewport canvas is sized from track math
  alone, then each cell is rendered → blitted → dropped, so peak memory is the
  bounded canvas + one in-flight child, not all `MAX_TOTAL_FRAMES` grids at
  once.
- **Frame-bomb bounds:** `MAX_FRAME_DEPTH=6`, `MAX_TOTAL_FRAMES=128` (a single
  global budget threaded by `&mut` through the recursion), `MAX_TRACKS_PER_DIMENSION=32`,
  `MAX_TRACK_VALUE` clamp, and a same-URL-on-fetch-path cycle check. The cycle
  check compares `Url::as_str()` without percent-decoding or case-folding, so
  `a%2ehtml`/`A.html` could evade it — but `MAX_FRAME_DEPTH` is an
  UNCONDITIONAL backstop, so no evasion can produce a hang, only bounded
  redundant work. Revisit: wire real URL normalization into `fetch::Url` (a
  broader concern) if a fixture needs it.
- **`<noframes>` never rendered** (Stele renders real frames); frame
  `scrolling`/`noresize`/`marginwidth`/`frameborder` ignored (v0). No
  separator/border drawn between frames (same reasoning as `Box` fragments
  painting nothing in tty).

## M3 — Forms

### D22 — form submit as a pure serializer; controls render as tty text placeholders
`form::serialize_submit` implements HTML 4.01 §17.13.2 as a PURE function (no
event wiring — a no-JS browser never runs `onsubmit`; a future interactive
shell calls this on the activating control). Form controls render as
synthesized TEXT (not empty boxes, which are invisible in the tty backend per
D17). v0 choices:
- **Blank text field filler is `_`, not spaces** — the inline engine collapses
  whitespace runs unconditionally in v1, so a space-padded field would collapse
  to one char. Placeholder glyphs: `[value]`/`[____]` inputs (password masked
  `*`), `[x]`/`[ ]` checkbox, `(*)`/`( )` radio, `[ label ]` buttons,
  `[ text v]` select, textarea first line truncated. Controls get
  `display:inline` (UA sheet) so they flow after their labels.
- **`type=file` → filename only, no multipart**; **`type=image` → plain named
  submit** (no click coordinates exist in a no-mouse/no-JS browser — treated
  like a plain submit when it's the activator, documented rather than faking
  `.x`/`.y`); **checkbox/radio absent `value` → `on`** (universal browser
  practice). `<select multiple>` contributes one pair per selected option;
  single-select contributes the selected (else first) option. GET replaces the
  action's query; POST sends the urlencoded body. Self-rolled percent-encoding
  (space→`+`, unreserved kept, else `%XX`). Revisit: a fixture needs multipart
  file upload (needs an interactive file picker — out of scope for the document
  web) or real image-button coordinates (needs a pointer).
- **Shared DOM-walk helpers live in crate-private `dom_util`** (one
  `DEPTH_CAP=100`, OOB-guarded `node_checked`), used by both `form` and
  `layout::box_tree`, so the two can't drift.

## M3 — Table layout

### D21 — tables as a bespoke measure-leaf; bounded + cached per-cell measurement
`Display::Table` subtrees are laid out by `layout::table_layout` + a new
`layout::block` measure-leaf (parallel to the inline engine): grid
auto-placement → taffy intrinsic-size measurement of each cell's
min/max-content + height → `solve_table` → cells painted at solved rects.
Forks taken:
- **Cost is bounded on hostile input.** Each cell costs several taffy
  sub-layouts (min-content + max-content + height, re-derived in `emit`), which
  the 262K *placement* cap (D18/`solve_table`) never accounted for — a wide
  table (tens of thousands of `<td>`s) would hang for minutes. **Choice:** a
  dedicated `MAX_TABLE_MEASURED_CELLS = 2_000` checked cheaply (via
  `place_grid`'s cell count) BEFORE any measurement; over-cap tables degrade
  to plain block layout (cells as stacked blocks — total, cheap), same as an
  over-`TABLE_DEPTH_CAP` table. Plus a `RefCell` cache (keyed on
  `available_width`, since column resolution depends on it) so `emit` reuses
  measure's solved layout instead of recomputing (~7×→~3× per cell). Real 1996
  tables (hundreds of cells) are never affected. Revisit: raise the cap or add
  a `table-layout: fixed` fast path if a real fixture needs a bigger table.
- **Nested-table depth cap `TABLE_DEPTH_CAP = 2`** (empirically: cost
  multiplies per nesting level — a budget of 8 caused a 15-min runaway). One
  table nested in a cell renders; deeper degrades to block. Revisit: never for
  the document web.
- **Border-spacing is a fixed constant** (8px h / 0px v), not CSS-driven —
  `ComputedStyle` has no `border-spacing` field (frozen). Revisit: a fixture
  needs `border-spacing`/`cellspacing` → freeze-amend a field.
- **M3 simplifications (deferred):** `table-layout: fixed`, `<caption>`/
  `<colgroup>`/`<col>`, `vertical-align` (cells top-align, not middle), and
  author `<style>` stylesheets (not yet collected into the cascade anywhere in
  the codebase — a separate gap, pre-existing). Revisit each at its milestone.

## M3 — Freeze amendment: table cell spans

### D20 — `BoxContent::TableCell` carries colspan/rowspan into LayoutNode
`colspan`/`rowspan` are HTML attributes on `<td>`/`<th>`, but `box_tree`
produces `LayoutNode`s that carry only `ComputedStyle` + `BoxContent` +
children — attributes are dropped. The table column solver (P8) needs the
spans to build the grid, and (unlike inline content) the layout engine can't
recover them. **Options:** (a) add a field to `LayoutNode` (breaks every
literal constructor across the tests); (b) add a `BoxContent` variant carrying
the spans. **Choice: (b)** — `BoxContent::TableCell { colspan: u16, rowspan:
u16 }`, additive, touched only by the code that builds/consumes cells (existing
`Container`/`Text`/`Replaced` literals unaffected). `box_tree` populates it for
`display: table-cell` nodes, defaulting missing/unparseable/zero to 1 and
clamping to HTML's limits (colspan ≤ 1000, rowspan ≤ 65534) so downstream holds
only sane values. Until the table-layout packet, a `TableCell` translates
exactly like a `Container` (stacked block) in all three `layout::block`
matches. Revisit: never — this is the stable carrier the table-layout packet
reads.

## M3 — Freeze amendment: CSS table Display values

### D19 — table display values land as a marker, block-fallback until integration
Real table layout needs the layout engine to RECOGNIZE table subtrees, but the
frozen `Display` enum had no table values and `LayoutNode` carries no table
marker. **Options:** (a) recognize tables purely by element tag in box_tree;
(b) add `display: table/table-row/table-cell` values (CSS-idiomatic, "element
semantics live in the UA sheet" per charter). **Choice: (b)** — a sanctioned,
additive freeze amendment (brief §10): `Display::{Table, TableRow, TableCell,
TableRowGroup}` appended (existing variants/order/initial-value unchanged), the
value parser + UA sheet wired. To keep the tree green with zero regressions,
`block::map_display` (the only exhaustive `Display` match) maps all four to
taffy `Block` for now — so a `<table>` currently renders as stacked block boxes
(visually wrong, but total and green). Explicit arms, no catch-all `_`, so the
real table-layout packet gets compiler-guided TODOs. Revisit: the next packet
wires `solve_table` (cell min/max measurement → column widths → fixed flex
bases) behind these markers. Note: `table` is left in the generic block
selector group and overridden to `display:table` by UA source order (equal
specificity, later wins) — standard cascade behavior, cascade-tested.

## P8 — Table column solver (Wave 2)

### D18 — standalone pre-placed table solver; bounded on hostile specs
`layout::table::solve_table` is the CSS 2.1 §17.5.2.2 auto-layout column/row
solver, built standalone (integration deferred to M3 + a freeze amendment).
Forks taken:
- **Pre-placed, not auto-flowing.** Cells arrive with explicit
  `col`/`row`/`colspan`/`rowspan` and already-measured `min_content`/
  `max_content`/`intrinsic_height`; the solver does NOT measure text or
  auto-flow cells into free slots (that's the box-tree caller's job at
  integration). Overlapping/out-of-range cells are skipped (→ `Rect::default()`,
  preserving 1:1 output correspondence with `spec.cells`), never a panic.
- **Bounded on hostile input.** Per-dimension `MAX_GRID_DIM=4096` AND a grid-
  area cap `MAX_GRID_CELLS=262_144`; placement uses an occupied-slot bitset
  (not an O(n²) scan) plus a `placement_budget` capping total slot-reads, so
  total work is O(grid area) regardless of `cells.len()` — a huge hostile
  `<table>` can't hang the process (not just can't panic). All float inputs
  sanitized (NaN/±inf/negative → 0); all float OUTPUTS scrubbed to finite too,
  so extreme magnitudes can't leak inf/NaN.
- **v1 algorithm choices (documented):** over-constrained (`available >=
  sum_max`) → columns at max, leftover NOT stretched/distributed; colspan
  spanning-excess distributed proportional to each column's `max_i` (even
  split if the max weights are zero), with a final `max_i >= min_i` clamp;
  rowspan excess split evenly across spanned rows (no row "max" analog);
  border-spacing between adjacent cells only (`n-1` gaps), no outer edge.
  Revisit at M3 integration if a fixture needs table-width stretch or the
  fixed-layout algorithm (`table-layout: fixed`).

## P7 — tty render pipeline (Wave 2 / M2)

### D17 — tty grid bounds + cell-mapping scope calls
The tty backend renders fragments into a character grid; forks taken to keep
it total and honest:
- **Grid allocation is bounded on BOTH axes.** `MAX_GRID_ROWS=10_000`
  (derived from layout) already bounded rows; `MAX_GRID_COLS=2_000` now bounds
  columns, which are directly user/attacker-controlled via `--cols` (a single
  flag drove a multi-GB allocation → capacity-overflow/OOM abort under
  `panic=abort`, on ANY document). Clamp happens first thing in `render`;
  `rows_needed==0` short-circuits before sizing a row (`vec![elem;n]` evaluates
  `elem` once regardless of `n`). Worst case grid = 2000×10000×4B = 80MB —
  bounded, and 2000 cols is far past any real terminal. Revisit: a fixture
  legitimately needs a wider grid (none should).
- **One column per char, ignoring per-glyph advance (known limitation,
  deferred).** `write_marker` advances one grid column per `char`, but
  `BitmapFont::advance` scales with font-size (h1@32px is 16px/char). A single
  uniformly-styled run alone on its line (every heading/para in basic.html) is
  fine; two `Text` fragments of different font-size sharing one line box would
  misalign. Inherent to mapping size-scaled layout onto a fixed 8px tty cell;
  documented in code, not fixed. Revisit: a fixture mixes inline font sizes on
  one line — then either lay tty out with a uniform cell metric or snap runs.
- **A3 acceptance runs under the pinned toolchain.** `accept.sh` A3 (tty-golden
  diff) is cargo-dependent; it runs in the CI `build` job (pinned
  `nightly-2026-07-15`) via `--tty-only`, with no `+nightly` override (charter
  C9), and degrades to PENDING where cargo is absent (the `accept` job) rather
  than failing. Goldens are blessed only via `accept.sh --bless` after an
  independent reviewer countersigns (brief §10) — an implementer never blesses
  their own.
## Hardening — recursion totality (cascade + parser)

### D15 — cascade made total by an explicit-stack rewrite, not a depth cap
`style::cascade`'s recursive `visit` had no depth bound and `SIGABRT`ed
(stack overflow) on a DOM nested ~3000 deep — reachable before layout, so
layout's `DEPTH_CAP` (D14) didn't protect it. **Options:** (a) reuse the
D14 depth-cap-and-degrade pattern (cap at 100, fill deeper nodes with a
degraded inherited/default style); (b) rewrite the walk iteratively with an
explicit heap stack. **Choice: (b).** Unlike layout — where taffy's own
recursion also has to be bounded, so a cap is unavoidable and >100-deep
boxes are genuinely pathological to render — cascade is pure tree walking we
fully own, so an explicit-stack (`Vec<Frame>`, `Enter`/`Exit`) rewrite
removes the crash with **zero correctness loss**: every node at any depth
still resolves its true inherited style, rather than degrading past a cap.
Semantics preserved exactly (ancestors chain, parent propagation, text-takes-
parent, source order). Revisit-trigger: none expected; if a profiler ever
shows the per-node `ComputedStyle` clones into frames hurt on the 486, switch
frames to carry an index/handle instead of an owned style.

### D16 — parser left as-is (already total at depth); guard-tested
`dom::parser` was audited for the same crash and found **already total**: it
drives an explicit `Vec`-backed open-element stack, not per-nesting-level
recursion, so 5000 nested (or 5000 unclosed) tags parse without overflow.
**Choice:** change nothing, add totality guard tests so a future refactor
that reintroduced recursion would be caught. Revisit-trigger: a parser change
that adds a recursive descent over nesting depth — re-audit then.

## P6 — Layout: block flow + inline engine (Wave 2)

### D14 — taffy flex substrate; layout is total via a depth cap; M2 scope calls
The layout engine is charter §158's "solvers over a flex substrate": **taffy
0.13** supplies block/flex box-math (block flow = degenerate column flex),
while inline layout is bespoke off measure-function leaves. Forks taken:
- **taffy trimmed hard.** `default-features = false`, features
  `["std","taffy_tree","flexbox","block_layout","content_size"]`. Dropped
  `grid`/`float_layout`/`detailed_layout_info`/`calc` (and transitive
  `smallvec`): no CSS grid in the dialect, our floats are bespoke-inline (M4)
  not taffy-side, no `calc()`. Serves the A2 ≤2MB budget and the C8 vendoring
  surface. Revisit: if a fixture ever needs CSS grid (it won't — out of
  dialect) or taffy-native floats.
- **Layout is total via `DEPTH_CAP = 100`.** The recursive tree walk
  (`translate`/`flatten_inline`/`emit`) plus taffy's own `compute_layout` had
  no depth bound; ~200 nested `Container`s overflowed the stack — a
  guard-page `SIGABRT` that `panic="abort"` cannot catch (uncatchable process
  death), reachable from a few hundred bytes of hostile/generated HTML.
  **Choice:** cap descent at depth 100 (well under the ~180–200 empirical
  floor, with margin for taffy's frames and the musl i486 stack); over-deep
  subtrees degrade to empty boxes rather than crashing (fallback-ladder
  ethos: keep the pipeline green). Capping `translate` bounds taffy's compute
  and `emit` for free (both only see the capped tree). Revisit: if a real
  document legitimately nests >100 deep (none should — that's already
  pathological), raise the cap or move to an explicit-stack iterative walk.
- **M2 scope simplifications (all bounded, none silent data loss on M2
  fixtures):** margin-collapsing not implemented (each block's margins apply
  independently); `Replaced` paints as a placeholder `Box` (no pixel data
  until P9); inline elements get no own background/border box (only block
  boxes paint); mixed block+inline children fold each maximal inline run into
  one taffy leaf (an approximation of CSS anonymous block boxes — nothing
  dropped); empty/whitespace-only text → zero lines; `white-space: pre`
  parsed but not honored (always collapses). **Deferred to M4** (with the
  image + float work, when `Replaced` carries pixels): a non-floated inline
  `<img>` between text sits inline instead of breaking flow, and a `Replaced`
  grandchild nested in an inline container gets a box instead of being
  dropped. No M2 fixture (basic.html) exercises inline images. Revisit each
  at its milestone.

## P4 — Image decoders (Wave 1)

### D13 — Decode caps & unsupported-format policy for hostile image bytes
Image bytes are attacker-controlled and the target is `panic=abort` (any
reachable panic/OOM is a hard, uncatchable crash), so the decoders enforce a
budget and degrade — never trust a decoder-declared dimension. **Choices:**
(a) a shared 64M-px cap (`MAX_DECODE_PIXELS`) rejects decompression-bomb
dimensions as `DecodeError::Unsupported` *before* any proportional allocation;
critically, JPEG checks it against the SOF frame header (`read_info`) **before**
`decode()`, because a progressive JPEG allocates its full coefficient buffer off
the untrusted width×height up front (a review Critical — a crafted 25-byte file
otherwise drove a multi-GB allocation). (b) The `gif` crate's own per-frame
memory limit is pinned to `MAX_DECODE_PIXELS*4` bytes so `check_pixel_cap`, not
the crate's stricter 50MB default, is the single authoritative gate. (c) Formats
recognized-but-unimplemented are `DecodeError::Unsupported(_)` so the caller
falls back to `alt` text (brief §6 L4), never a panic or garbage pixels:
**CMYK/YCCK JPEG** (no color-managed CMYK→RGB in v0) and 16-bit `L16` JPEG are
Unsupported; **APNG** is not decoded (only GIF animation is required by the
brief). Revisit-trigger: a real fixture needs a bigger cap, CMYK JPEG, or APNG —
raise the cap / add a color transform / add an APNG path then; low urgency for
the document web of 1996.

## P3 — Fetch (Wave 1)

### D12 — Cookie `Domain=` validated against the responding host; no PSL
Review caught a Critical bug: `parse_set_cookie` stored an explicit
`Domain=` attribute verbatim with no check against who actually sent it, so
a response from `attacker.test` could plant a cookie scoped to
`example.com` (cross-origin cookie injection), and `Domain=com` was
accepted as a supercookie for every `*.com` site. **Fix (RFC 6265 §5.3 step
6):** a `Domain=` cookie is now accepted only if the responding host
domain-matches it (`domain_matches(candidate, url.host())`); otherwise the
whole cookie is rejected (never silently downgraded to host-only). Since v0
has no public-suffix list, a second heuristic guard rejects any `Domain=`
value with no embedded dot (`com`, `localhost`, ...) outright — this is a
heuristic, not full PSL coverage: a two-label public suffix like `co.uk`
would still slip through. Also fixed in the same pass: `domain_matches`
now requires exact-string equality (not RFC 6265 §5.1.3 suffix matching)
whenever either side of the comparison is an IP-literal, so a stored
`.127.0.0.1` can never suffix-match `foo.127.0.0.1`. Revisit-trigger: a
fixture needs real public-suffix-aware matching (e.g. rejecting
`Domain=co.uk` specifically) — vendor a PSL table then; low urgency since
v0 has no third-party cookies to begin with (brief §4).

### D10 — Cookie domain convention: leading `.` encodes "subdomains match"
The frozen `Cookie` shape (`domain`, `path`, `name`, `value`, `secure`) has
no separate host-only/subdomain flag, but both `header_for`'s domain-match
and the Netscape jar format's second column need one. **Choice:** when a
`Set-Cookie` carries an explicit `Domain=` attribute, store the domain with
a leading `.` (subdomain matching enabled, RFC 6265 domain-match); a
host-only cookie (no `Domain=`) stores the bare host (exact match only).
`to_netscape`'s `TRUE`/`FALSE` flag column falls straight out of
`domain.starts_with('.')` with no extra field. Revisit-trigger: never,
unless a fixture needs public-suffix-aware domain matching (not attempted
in v0 — no third-party cookies per brief §4 makes this low-risk).

### D9 — Cookie expiry: every cookie is a session cookie in v0
`Expires`/`Max-Age` are parsed off the `Set-Cookie` header (so parsing
doesn't choke on them) and then discarded — the frozen `Cookie` struct has
no field to store an expiry in, and charter C6 only requires a plain-file
jar, not eviction semantics. **Choice:** treat every stored cookie as a
session cookie; `to_netscape`'s expiration column is always `0`.
Revisit-trigger: a fixture or the Lua chair needs persistent (non-session)
cookies across restarts — then add an expiry field (a freeze-packet change,
since `Cookie` is a frozen type) and stop ignoring `Max-Age`/`Expires`.

### D8 — Bespoke HTTP/1.1 over `std::net::TcpStream`, not `httparse`
The brief (§4, §5) names `httparse` as the HTTP layer's crate. P3 needs to
land now, but the crate-vendoring apparatus (needed to bring in *any*
external crate under charter C8's "vendored + attested" rule) is being set
up separately ahead of P4. Options: (a) block P3 on vendoring landing first;
(b) hand-roll HTTP/1.1 parsing, std-only. **Choice: (b).** A bespoke
request formatter + total (never-panics) response parser — status line,
case-insensitive/folded headers, Content-Length and chunked bodies — is a
few hundred lines over `std::net::TcpStream`, unblocks the whole Wave 1
fetch packet immediately, and adds zero dependencies to `Cargo.toml`/
`Cargo.lock` (verified: both unchanged by this packet). Revisit-trigger:
once the vendoring apparatus lands and P4 needs it anyway, consider
swapping this hand-rolled parser for `httparse` if a fixture exposes a
real-world HTTP/1.1 edge case (e.g. more exotic chunk-extension syntax)
that's cheaper to get from a maintained parser than to keep hand-fixing.

### D11 — gzip deferred to a later packet
`Content-Encoding: gzip` (brief §4/§5, via `miniz_oxide`) is out of scope
for P3 for the same vendoring-not-ready-yet reason as D8. **Choice:** the
client advertises `Accept-Encoding: identity` only (never claims to accept
gzip it can't decode), and the fixture server always answers with identity
encoding, so no test in this packet exercises decompression. `Response`'s
`body` doc comment already promises "gzip already inflated" for whenever
that packet lands. Revisit-trigger: `miniz_oxide` is vendored — wire gzip
decoding into `read_response`'s body-decoding step, gated on a
`Content-Encoding: gzip` response header.

## M0 — Toolchain

### D1 — Build substrate: GitHub Actions running the monolith-builder image
Options: (a) run the image locally; (b) a fallback Debian/Ubuntu toolchain;
(c) GitHub Actions job containers. The working environment has no container
runtime and no root (can't install one), so (a) is impossible here and (b)
was explicitly ruled out by the operator (and by charter C11). GitHub-hosted
runners have Docker and run the image directly via `jobs.<id>.container`.
**Choice: (c).** The image is public on ghcr, so no registry secret is
needed. Revisit-trigger: a local/self-hosted runner with the image becomes
available, or CI minutes become a constraint.

### D2 — Toolchain pinned to nightly-2026-07-15
The image ships `nightly-2026-07-15` as the active default (rustc
1.99.0-nightly, da80ed070 2026-07-14) with `rust-src` already present.
**Choice:** pin exactly that in `rust-toolchain.toml` so the build is
reproducible and offline (no rustup download). Revisit-trigger: the image
updates its default nightly, or a needed feature forces a bump — repin then.

### D3 — Hardware x87 float, not soft-float (486SX is a known gap)
The brief's L2 ladder allows hardware float with a documented 486SX gap. The
image's musl cross toolchain (`i486-linux-musl-`) is a standard hardware-float
musl; matching it avoids a soft-float musl mismatch fight. **Choice:** target
spec carries `features: -mmx,-sse,-sse2` (cpu=i486 already implies no SSE/MMX)
and hardware x87 float — confirmed by `--print cfg` reporting `target_feature="x87"`.
Consequence: **486SX (no FPU) is unsupported in v0.1; 486DX/DX2 (with FPU),
including the myth's DX2, are supported.** Revisit-trigger: 486SX support is
ever required — then build a soft-float musl variant.

### D4 — max-atomic-width = 32 (no 64-bit atomics on a 486)
The i486 lacks CMPXCHG8B (introduced on the Pentium), so 64-bit atomics can't
be lock-free. **Choice:** target spec sets `max-atomic-width: 32` (charter C9).
`--print cfg` confirms `target_has_atomic` tops out at 32. 64-bit atomic ops
in std lower to `__atomic_*` libcalls supplied by compiler-builtins.
Revisit-trigger: link errors on `__atomic_*_8` symbols — then ensure the
compiler-builtins atomics/libatomic shim is linked.

### D5 — A4 executes the binary under qemu on the ubuntu host, not in-image
qemu is absent from the monolith-builder image (confirmed by the substrate
run), and installing it on gentoo means a slow `emerge`. The i486 binary is
fully static (crt-static), so it needs nothing from the build image at
runtime. **Choice:** two-job CI — `build` in the image, `accept` on the plain
ubuntu host where `qemu-user` is one `apt-get` away. Revisit-trigger: a reason
to execute inside the image (e.g. testing image-provided runtime bits) — then
add a static qemu-i386 to the image or the job.

### D7 — libunwind shim: alias libgcc_eh.a as libunwind.a
std's musl `unwind` crate links `-lunwind` (LLVM's libunwind), but the image's
cross toolchain is GCC-based and ships `libgcc_eh.a` (same `_Unwind_*` API)
instead. With self-contained linking off there is no bundled libunwind to fall
back on. Options: (a) build LLVM libunwind in-tree (needs llvm sources absent
from rust-src); (b) provide libunwind. **Choice: (b)** — symlink the cross
gcc's `libgcc_eh.a` (found via `-print-file-name`) as `libunwind.a` on the link
search path. Since `panic=abort` never unwinds, the `_Unwind_*` symbols resolve
but are never called. Revisit-trigger: unwinding is ever enabled, or the image
starts shipping a real libunwind — then link that instead.

### D6 — cargo-auditable / cargo-audit deferred to M6
Both are absent from the image (substrate run). They serve A6/C11 (attested
provenance, audit-clean deps), which the brief scopes to M6, not M0.
**Choice:** defer; M0 gates only on A1 + A4. Revisit-trigger: M6 hardening —
install/vendor them then, or bake them into the image.

### D74 — the audit tooling has a floor as well as a fast path
D73 proposes the image-pin indirection and `tools/monolith-builder-audit.Dockerfile`,
which layer `cargo-auditable` + `cargo-audit` on top of the pinned digest. That
is the right shape, but it has one dependency we do not control: publishing the
new image needs `.github/workflows/rebuild-monolith-builder.yml` on origin, and
pushing anything under `.github/workflows` needs a `workflow`-scoped credential
no agent can mint (DCX-137). A6 therefore could not go live at M6 on our own.
**Choice:** keep the image layer as the fast path, and add
`ci/ensure-audit-tools.sh` as the floor. It is a no-op when the tools are on
PATH and otherwise `cargo install`s them at the same two version pins the
Dockerfile uses. `accept.sh`'s A6 block calls it and reports the result as
PENDING either way — the script exits 3, not 1, when the tools are absent and
uninstallable, so an offline `accept.sh` run does not turn red over tooling it
was never going to use until M6. Nothing under `.github/` changes, so this is an
ordinary repo edit a `repo`-scoped token can land.
The two version pins now exist in two places (this script and the Dockerfile);
the script's header says so, and either copy moving without the other is a
review catch, not a silent drift — an acceptable cost for removing the
credential dependency from the critical path.
Revisit-trigger: the rebuilt image is published and re-pinned. The bootstrap
then becomes a permanent no-op and can stay as insurance, or be dropped.

### D75 — the A6/C8 critical path is the bootstrap floor, not a new image
The board offered two routes to get `cargo-auditable` + `cargo-audit` into the
pinned `monolith-builder`: **Path A**, layer them in-repo via
`tools/monolith-builder-audit.Dockerfile` driven by a new
`.github/workflows/rebuild-monolith-builder.yml`; **Path B**, bake them into the
upstream image in `tuckermclean/linux-live-iso-factory` and re-pin
`ci/monolith-builder.image` to the new digest. Path B was put forward as a way
around the fact that no agent holds a `workflow`-scoped credential (DCX-151).
**It is not.** On `origin/main` the digest is still hard-coded inline at
`.github/workflows/build-substrate.yml:29` and in `m0-acceptance.yml`;
`ci/monolith-builder.image` does not exist on `main` at all, and nothing reads
it. The D73 indirection that would make a re-pin an ordinary file edit lives
only on unmerged branches, and *landing that indirection is itself the
`.github/workflows` push DCX-151 blocks*. So Path B's "the only in-repo change
is one line in `ci/monolith-builder.image`" is true only after a workflow push
that we cannot make — it removes one workflow file from the ask (three down to
two), not the credential dependency. It also buys a cross-repo obligation: the
upstream `build.yml` keys its rebuild off the Dockerfile hash, so adding a
`cargo install` there forces a full multi-GB crossdev/Gentoo base-tools rebuild
for a build-time convenience of ours.
**Choice:** neither is the critical path. **D74's `ci/ensure-audit-tools.sh` is**
— it is three ordinary repo files (script, `accept.sh` hook, this entry), it is
invoked by the *unmodified* `m0-acceptance.yml` through the `./accept.sh` steps
it already runs, and it touches nothing under `.github/`. That genuinely takes
DCX-151 off the A6/C8 critical path. Path A stays as the fast path, gated on the
GitHub App push. Path B stays as the eventual cleanup and is exactly D73's own
revisit-trigger ("the base image starts shipping these tools itself"), to be
raised upstream as a PR, not waited on.
Revisit-trigger: a `workflow`-scoped push becomes possible (then land Path A and
the indirection together), or upstream ships the tools (then Path B, and the
bootstrap becomes a permanent no-op).

### D76 — Reuse one verified HTTPS connection for sequential GETs (F06)

A separate help probe and five handshakes made a five-resource page costly
on a DX2/66. Keeping the cached probe still requires a second process.
F06 selects a single delegated client with D53 verification options required
on the actual invocation. Missing options must terminate the request with a
diagnostic. Never retry with weaker verification. Keep the pipe open only
where HTTP framing permits reuse. Revisit if a provider ignores required
options or the guest memory profile regresses. The prototype cost was
−1,750 gzip bytes against its matched experimental control. Measure again
against main when implementing F06.
