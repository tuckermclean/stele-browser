# G08 — fixture-attribution

| Track | Deps | Unlocks | Size |
|---|---|---|---|
| goldens | none | none | S |

**Owns:** `fixtures/THIRD-PARTY.md`, `tests/third_party_fixtures.rs`
**Resolves:** #139

## Purpose

Some test fixtures are copies of third-party pages, and nothing in the repository gives their licence:
`fixtures/httpforever.html` and `fixtures/evidence/httpforever.*` (G07; the page says "Licensed CC BY-SA 4.0",
Scott Helme, httpforever.com), `fixtures/css1-float-5526c.html` and `fixtures/evidence/css1-float-5526c.reference.gif`
(G05; copies from the W3C CSS1 test suite) and `fixtures/acid2.html` (G05; the Acid2 test page of the Web
Standards Project). `fixtures/evidence/README.md` (G07) records where the evidence came from, not under which
licence. The owner decided on the issue: keep every fixture, attribute them where it makes sense in a
third-party note, and replace nothing. This node adds that note and a check that keeps it complete.

## Tests

- `tests/third_party_fixtures.rs` (new): parses `fixtures/THIRD-PARTY.md` and checks it against the files under
  `fixtures/`; and runs the same check on a temporary fixtures directory the test writes, to show it fails for
  an unlisted copied fixture.
- Red target: `cargo test --locked --jobs 2 --test third_party_fixtures -- --test-threads=2`.

## Changes

1. `fixtures/THIRD-PARTY.md` lists each copied fixture file (or glob of files) with its source (a URL), its
   author and its licence, and for a licence that asks for it (CC BY-SA 4.0) a link to the licence text:
   httpforever (Scott Helme, CC BY-SA 4.0), the W3C CSS1 test page and its reference GIF, and Acid2. It says
   that a fixture copied from elsewhere gets an entry. *G08-AC-1, G08-AC-2.*
2. The check: every entry names files that exist and has a source, an author and a licence; and every file
   under `fixtures/` whose text carries a third-party marker (case-insensitive `licensed`, `license`,
   `licence`, `copyright` as a word, `creative commons`, `CC BY`) is covered by an entry. Character-reference
   tests such as `&copy;` and the phrase "all rights reserved" are not markers. *G08-AC-3, G08-AC-4.*

## Gate

- **G08-AC-1** — `fixtures/THIRD-PARTY.md` has entries covering `fixtures/httpforever.html`, every `fixtures/evidence/httpforever.*` file, `fixtures/css1-float-5526c.html`, `fixtures/evidence/css1-float-5526c.reference.gif` and `fixtures/acid2.html`. *Verify:* `cargo test --locked --jobs 2 --test third_party_fixtures -- --test-threads=2` exits 0.
- **G08-AC-2** — Each entry names a source, an author and a licence, and the httpforever entry links the CC BY-SA 4.0 licence text. *Verify:* `cargo test --locked --jobs 2 --test third_party_fixtures -- --test-threads=2` exits 0.
- **G08-AC-3** — The check passes on the repository's `fixtures/` and fails on a fixtures directory holding an unlisted file whose text says "Licensed CC BY-SA 4.0", and on an entry that names a file that does not exist. *Verify:* `cargo test --locked --jobs 2 --test third_party_fixtures -- --test-threads=2` exits 0.
- **G08-AC-4** — No fixture or golden changes: every existing golden test still passes. *Verify:* `CARGO_BUILD_JOBS=2 ./accept.sh --tty-only` exits 0 apart from `gate.known_red`, and `git diff --stat origin/main -- fixtures goldens` lists only `fixtures/THIRD-PARTY.md`.

## Risks

- The marker list is a heuristic: a copied page with no licence words is caught only by review. The note's
  rule ("a copied fixture gets an entry") is what binds; the check catches the common case.
- Today only the httpforever files carry a marker; `fixtures/entities.html`, `fixtures/soup.html` and
  `fixtures/kitchen-sink.html` test `&copy;`, which is not a marker, and `fixtures/kitchen-sink.html:30` (Stele's
  own page, G07) says "all rights reserved" next to it, which is why that phrase is not a marker.
- The W3C and Acid2 licence terms are to be read from their sources when the entry is written, not assumed.
- Size: no change to `stele-i486`.
