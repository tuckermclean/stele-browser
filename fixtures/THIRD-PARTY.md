# Third-party fixtures

Some files in this directory were copied from elsewhere: a page, a stylesheet, an image or a
capture. This note records where each came from, who made it and under what licence.

The rule: a fixture copied from elsewhere gets an entry here, with `Files`, `Source`, `Author`
and `Licence`, and a link to the licence text where the licence asks for one. Paths in `Files`
are relative to `fixtures/`; a `*` is allowed in the last segment.

`tests/third_party_fixtures.rs` checks that every entry names existing files and that any
fixture whose text carries licence or copyright words is covered by an entry. The rule binds
even where that check cannot see it, for example in a binary image or a capture.

## httpforever
- **Files:** `httpforever.html`, `evidence/httpforever.*`
- **Source:** https://httpforever.com/
- **Author:** Scott Helme
- **Licence:** CC BY-SA 4.0 (the page footer says "Licensed CC BY-SA 4.0") - https://creativecommons.org/licenses/by-sa/4.0/
- **Changes:** `httpforever.html` inlines the external `style.css` of the original. `evidence/httpforever.raw.html` and `evidence/httpforever.style.css` are byte copies. `evidence/httpforever.chrome-reference.pdf` is a Chrome print-to-PDF capture of the live page. See `evidence/README.md`.

## css1-float-5526c
- **Files:** `css1-float-5526c.html`, `evidence/css1-float-5526c.reference.gif`
- **Source:** https://www.w3.org/Style/CSS/Test/CSS1/current/test5526c.htm and https://www.w3.org/Style/CSS/Test/CSS1/current/sec5526c.gif
- **Author:** CSS1 Test Suite, a joint effort of the World Wide Web Consortium, the National Institute of Standards and Technology and Case Western Reserve University, mainly written by Eric Meyer (CWRU), Håkon Wium Lie (W3C) and Tim Boland (NIST); Test 5.5.26c derives from the box model "acid test" of Todd Fahrner, re-used with his permission (https://www.w3.org/Style/CSS/Test/CSS1/current/tsack.html)
- **Licence:** W3C Document License - https://www.w3.org/copyright/document-license-2023/ . The suite pages carry no notice of their own; W3C publishes documents on its site under this licence unless they state otherwise (https://www.w3.org/copyright/intellectual-rights/). Copyright © 1998 World Wide Web Consortium.
- **Changes:** None; both files are byte-for-byte copies.

## acid2
- **Files:** `acid2.html`
- **Source:** https://www.webstandards.org/files/acid2/test.html (canonical host acid2.acidtests.org)
- **Author:** Ian Hickson with Håkon Wium Lie, published by The Web Standards Project
- **Licence:** None stated at the source: the Web Standards Project pages carry no licence or copyright statement. No licence is claimed here.
- **Changes:** One offline-CI adaptation: the nested object's external `data="http://www.damowmow.com/404/"` became `data="404"`. Otherwise as published.
