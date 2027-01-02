# What broke after the click? Stele and Chromium with JavaScript off

[Measurements, destination URLs, forum IDs and input hashes](results.csv) · [Offline scorer](compare.py)

**Start at [rank 27](#27) if you want to see the failure that exposed the collapsed story.** This is a compatibility sample with three targeted repairs, not a WPT pass rate.

## The sample and the comparison

Snapshot: 2 January 2027 at 06:16 UTC (1 January at 22:16 Pacific). This is one ordered front page of Hacker News. I followed all 30 story links, including the five links to discussion threads. There were 28 successful HTML destinations: 23 external and five HN items. The Times returned HTTP 403. The CSB document is a 6,868,959-byte PDF 1.7. I verified its signature and excluded it from renderer scores. The HN list and HTTP Forever are two additional controls, outside the 30 ranks.

Chromium 156.0.8078.159 and Stele rendered identical frozen HTML bytes at 800 × 600, light default, scale one, initial viewport. Chromium script execution was disabled before navigation. A separate JavaScript sentinel rendered the static version and noscript text. JS and frames were omitted from the replay; both renderers received the same selected CSS and img src assets. Chromium also had an offline network policy. No live app interaction or script-generated article was expected. Links in this report open the sources only if clicked.

The snapshot used the final URL as the base for relative paths. It fetched up to 12 linked sheets and 8 distinct image sources per destination (206 of 207 scheduled assets saved). The one failed sheet was a Blogger authorization stylesheet on rank 4. The harness did not crawl web fonts, media, background URLs, responsive srcsets or recursive imports. No external-site source is bundled here. Chromium got the files from loopback, Stele from disk. The exercise measures static rendering with a shared limited resource set. It is not a network, TLS, or whole-browser standards test.

## What changed in the browser

I compared the main build with three general fixes. On the frozen page at rank 27, the article h1 changed from **40 × 1083 to 720 × 87 CSS pixels**. Chromium measured 720 × 87. The article image came back into the first screen. Named Grid spans were landing in unrelated tracks. On HTTP Forever, restoring ellipse radii and the center changed only the 40-pixel band under the green header. The shape is fixed; the switcher text still needs attention.

Of the 28 destinations returning successful HTML, 15 had one unambiguous article-scale H1 in both engines. Within a 20% width tolerance they went from **14/15 to 15/15**. That measures the box and says nothing about the typeface. The median first-fold color error stayed 9.41. The largest error, rank 27, fell from 68.58 to 11.94. The word coverage there rose from 73.91% to 95.65%. In the fixed-src corpus 29 out of 31 screenshot pairs stayed byte-identical, including both the sparse pages and pages with known defects. This is a regression result, not a claim that those pages were already correct.

## Extra image experiment · rank 21

An independent replay restores the publisher’s responsive image choices for the lead illustration, including its sizes attribute and real 520w, 768w, 1536w and 2560w files. Chromium selected 1536w. Stele selected the same file, then rejected its 1,327,104 decoded pixels. The new build prefers the supplied 768 × 432 source. It paints an 800 × 450 image instead of a placeholder. Its PNG matches the forced 768w control byte for byte. The rank 21 row in the table deliberately keeps the original src-only pair for auditability.

The 1,048,576-pixel guard is a safety backstop, not a quality target. 768 × 432 costs 1,327,104 bytes for an RGBA surface. 1536 × 864 would take 5,308,416 bytes, before scratch space and other photos. The fix uses the declared ratio as a hint, never trusts the markup for an allocation, preserves a fitting first choice and adds no network round trip. It cannot rescue a single over-limit file when the publisher supplies no suitable small candidate.

## Scores and decision rules

Start with reading geometry. For each page with one measurable h1 in both layouts and a reference width of at least 100 px, compare CSS-pixel widths. A miss is more than 20% off Chromium. This is a local screen-reading threshold. The native layout trace and Chromium DOM snapshot report coordinates without matching glyphs. Do not count a missing or ambiguous match as success.

Color error measures how different the first viewport looks. Average RGB in 40 × 40 pixel tiles, then take the mean absolute channel difference over 300 tiles (0 identical averages; 255 maximum). Smaller is closer. It is sensitive to images, whitespace and vertical shifts. A blank document matching another blank document can score zero.

Word coverage is the multiset overlap of visible reference words with Stele’s terminal text dump, divided by the number of reference words. Count case-insensitive ASCII letters and digits in runs of at least two, retaining repetitions. This is a reading-content check across the dump, not an assertion that every word is visible at the same scroll position. It also counts fallback labels. Do not combine the three signals into a standards percentage.

## Plan in priority order

1. Implemented. Fix silent loss of article width first. A reduced two-child example shows numeric positions work but grid-column: main fails to find main-start and main-end. A separate HTTP Forever reduction shows the engine applying a centered ellipse no matter where the author places its center. Pin these in the real browser with independent authored colors. Retest the full list and keep the frozen golden set unchanged.

2. Triage occluded text and navigation next. Reduce the grey controls on rank 21, then inspect rank 30's banner and the navigation menu at rank 20. Compare another viewport before interpreting a responsive design choice as a CSS bug. Measure when and by how much a heading or link becomes obscured.

3. Candidate selection implemented for eligible img elements. Future work: test bounded decoding for images with no smaller source. On ranks 21 and 25 the saved hero images are 2,560 × 1,440 and 2,048 × 868. Both exceed Stele’s 1,048,576-pixel limit and both isolated src probes produced a placeholder. Smaller static copies painted. Do not raise the limit on the strength of this one site. Rank 29’s small 400 × 183 WebP worked as a file, but the original data URL showed a fallback. That is a different path.

4. Track font and button fidelity after the layout blockers. HTTP Forever still needs better title metrics and empty button label clipping. The charter deliberately uses embedded bitmap fonts. A page that supplies only an application shell with scripts disabled is outside this repair queue.

## Destination log

### 1 · [Stewart Brand has died](https://www.nytimes.com/2027/01/01/us/stewart-brand-dead.html)

Access challenge	HTTP 403. Stele shows the challenge instructions. Chromium hides that message. Neither received the obituary. First screen identical on both Stele builds.

### 2 · [StarCraft Ghost Full Game Restored (Mostly)](https://ghost.hack.build)

Sparse shell	Both show a navigation rail and Play button on an otherwise empty dark canvas. The game needs a runtime. First screen identical on both Stele builds.

### 3 · [Ask HN: What tools are you using to avoid AI lock in?](https://news.ycombinator.com/item?id=51147014)

Reading layout	Question and comments survive. The reply textarea is narrower and the right edge of the top bar clips. First screen identical on both Stele builds.

### 4 · [Stewart Brand Has Died](http://oldvcr.blogspot.com/2027/01/stewart-brand-has-died.html)

Column overflow	Photo is present. Fixed-width sidebar reaches past the right edge in both engines. One linked authorization sheet did not download. First screen identical on both Stele builds.

### 5 · [2026 in LLMs: The year of tools in a loop](https://simonwillison.net/2027/Jan/1/2026-in-llms/)

Overlay	The article is readable but the purple footer intrudes on the first list in Stele. First screen identical on both Stele builds.

### 6 · [TRELLIS.3](https://microsoft.github.io/TRELLIS.3/)

Media layout	A fallback tile takes space in the mosaic. The project name and headline are much smaller, with different line breaks. First screen identical on both Stele builds.

### 7 · [Fatal Runaway Reaction and Explosion at Givaudan Sense Colour (pdf)](https://www.csb.gov/assets/1/20/givaudan_investigation_report_publication.pdf)

Non-HTML	HTTP 206 confirmed a PDF 1.7 header and a total size of 6,868,959 bytes. There is no HTML viewport to score.

### 8 · [3D printing: How we print our own server parts](https://www.hetzner.com/blog/3-d-printing-how-we-print-our-own-server-parts/)

Typography	Header gradient and heading are in place. The reading-time line and two-line break differ. Both leave blank space below. First screen identical on both Stele builds.

### 9 · [Vim flaw allows Linux, macOS command execution when opening files](https://github.com/vim/vim/security/advisories/GHSA-f7c2-f595-5frh)

Navigation	GitHub's sign-in controls and product navigation take the fold in both engines. Icon and button treatments differ. First screen identical on both Stele builds.

### 10 · [Show HN: OoOpsie – Out-of-order pipeline simulator and interactive explorer](https://ooopsie.dev/)

Script dependency	After matching stylesheet origins both show the processor startup screen. The no-script warning is present. Stele also paints inactive toolbar controls. First screen identical on both Stele builds.

### 11 · [The 1931 Joy of Cooking’s ePub is ready for your phone or e-reader](https://blog.archive.org/2027/01/01/the-1931-joy-of-cookings-epub-is-ready-for-your-phone-or-e-reader/)

Typography	The book cover and archive sidebar are in the right columns. The title and opening paragraph wrap more tightly. First screen identical on both Stele builds.

### 12 · [What if the bottleneck is software demand, not supply?](https://codemanship.wordpress.com/2027/01/01/what-if-the-bottleneck-is-software-demand-not-supply/)

Near match	The navigation stack and logo mostly align. The image starts lower in Stele. No article text is expected above it. First screen identical on both Stele builds.

### 13 · [Detecting speech without AI in just 18 KiB of C](https://arxiv.org/abs/2612.49265)

Reading layout	Both article and download links survive. The compact bitmap headings and narrow metadata line pull the abstract upward. First screen identical on both Stele builds.

### 14 · [Turn your Mermaid architecture into claymotion](https://suvirbhargav.github.io/claymaid/)

Form paint	Stele paints an empty white form field at the top of the dark diagram well. Chromium leaves the well dark. The editor requires scripting. First screen identical on both Stele builds.

### 15 · [174 new Polymarket accounts bet 18.6x normal before the Iran strike](https://www.petervijeh.com/projects/iran-strike)

Chart fallback	The chart grid and title survive. The plotted marks differ without active scripts and animations. Do not infer numeric accuracy from the picture. First screen identical on both Stele builds.

### 16 · [Ask HN: What career will you switch to when AI replaces developers?](https://news.ycombinator.com/item?id=51146328)

Discussion	Headline and comments survive. The 600-pixel viewport puts the reply control and first answer lower in Stele. This is also the longest reference thread. First screen identical on both Stele builds.

### 17 · [Ask HN: What hidden gems did you ship in 2026?](https://news.ycombinator.com/item?id=51144935)

Discussion	The multi-line question wraps differently. The reply field is narrower. Replies still appear after the prompt. First screen identical on both Stele builds.

### 18 · [The frustrations of Show HN in the AI age](https://timjansen.id/p/feed/post/21)

Script dependency	Both stop at Loading with the author's no-script notice and feed link. There is no rendered post to compare. First screen identical on both Stele builds.

### 19 · [The Art of Spying](https://engelsbergideas.com/essays/the-art-of-spying/)

Reading layout	The masthead and lead photo frame the article. Navigation and the headline use smaller type and the menu paints a grey native button. First screen identical on both Stele builds.

### 20 · [River-1-Base: 2.66T-parameter open-weight model](https://river.ai/river-1-base)

Navigation	Chromium's expanded navigation occupies the upper 483 pixels. Stele collapses that area and starts the article immediately underneath the logo. First screen identical on both Stele builds.

### 21 · [Is there anything left in the dream of cold fusion?](https://www.quantamagazine.org/is-there-anything-left-in-the-dream-of-cold-fusion-20261102/)

Image budget and overlap	Grey controls overlap the headline. In a separate responsive replay the smaller author image now paints, though the grey rectangles still need a layout fix. See the image experiment. First screen identical on both Stele builds.

### 22 · [Tell HN: Travis CI shutting down by July 2027](https://news.ycombinator.com/item?id=51150413)

Discussion	The shutdown notice and the first replies are present. A smaller reply field and taller comment lines shift the thread. First screen identical on both Stele builds.

### 23 · [OpenAudible has been discontinued](https://openaudible.org/)

Near match	Simple linked paragraphs remain legible with matching outer margins. Text wraps differently in the fallback face. First screen identical on both Stele builds.

### 24 · [Ask HN: Print magazines worth supporting?](https://news.ycombinator.com/item?id=51149801)

Discussion	Headline and response controls survive. Vertical spacing accumulates down the reply tree. A static HN discussion, not an independent template. First screen identical on both Stele builds.

### 25 · [Helios (YC F26) Is Hiring a Founding Engineer in Boston](https://www.heliosinc.ai/engineer)

Background	The job title and Apply button survive. The sky is grey because the 2,048 × 868 WebP exceeds the decode guard. This image has no width-list alternative. First screen identical on both Stele builds.

### 26 · [Newer Claude seems more willing to implement user tracking](https://www.lesswrong.com/posts/3YpwxujY8wJmrtRgo/newer-claude-seems-more-willing-to-implement-user-tracking)

Sparse shell	Both references expose only a single x. The visible article is missing in the script-disabled source state. A white-to-white match is not a pass. First screen identical on both Stele builds.

<a id="27"></a>

### 27 · [Outperforming Rust's HashMap with 300 Lines of C](https://fredric-cover.me/outperforming-rusts-hashmap-with-300-lines-of-c/)

Grid collapse	The headline was only 40 px wide and 1083 px tall. Its image also fell into a side track. A reduced case isolates named grid lines. The named-track fix restored a 720 px title and made the author and hero image visible again. The title box fell from 1,083 px tall to 87 px; Chrome measured 87 px.

### 28 · [The Kernel is Optional: Running wi-fi drivers in userspace (video)](https://media.ccc.de/v/40c3-2663-the-kernel-is-optional-running-wi-fi-drivers-in-userspace)

Embedded media	The title is available, but Stele makes the dark navigation area taller. Neither reference supplies a playing video without a runtime. First screen identical on both Stele builds.

### 29 · [Weirdstuff Warehouse Reopens](https://weirdstuff.com/)

Inline image	The striped header and hanging sign survive. The inline data URL shows a boxed label even though the extracted file decodes at its original resolution. First screen identical on both Stele builds.

### 30 · [How Many Units Should Be in the Metric System? Even NIST Experts Disagree](https://www.nist.gov/blogs/taking-measure/how-many-units-should-be-metric-system-even-nist-experts-disagree)

Header wrapping	The two government notice columns stack and displace the search area. The headline is pushed down. Inspect flex sizing and the responsive banner rules. First screen identical on both Stele builds.

### 31 · [HTTP Forever](http://httpforever.com/)

Shape clipping	The decorative wave uses percentage ellipse radii and a bottom center. Stele paints a centered oval instead. The small palette button leaks a label. The wide, bottom-anchored ellipse now paints the bottom corners and preserves green above it. The heading and switcher still need work.

### 32 · [Hacker News front page](https://news.ycombinator.com/)

Index control	The orange bar and ordered links survive. Stele clips the far right and shows fewer complete stories in the same height. First screen identical on both Stele builds.



## Run the comparisons again

The deterministic gate is the seven independently authored PNG checks. No network is required after preparing the pinned engine and dependencies:

```sh
cargo test --locked --jobs 2 --test lodestone comparison_ -- --test-threads=2
```

For a reading study, freeze each destination and the two controls once. The URL list is in the CSV. Do not run two separate live crawls as a pair. Keep the response status, redirects, media types, acquisition time and SHA-256 of the matched input. Put the two outputs for each HTML response under the same rank directory. The PDF is an inventory entry only. Keep third-party source and images out of repository history.

* Capture Chromium PNG and DOMSnapshot from a clean, script-disabled profile with network restricted to a local mirror. Use viewport 800 × 600 at 1x and the top of the document. Save `chrome.png` and `chrome.json`. The latter contains `lines` (each entry a text run, x, y, width and height) and `info` (each element's uppercase tag, [x,y,width,height] and computed styles) in CSS pixels. The scorer only uses the bounds and text.
* For each binary, run `M23_LAYOUT_TRACE=/absolute/path/control.boxes stele --headless --viewport-height 600 --dump-png match.html control.png` and `stele --headless --dump-text match.html >control.text`. Repeat with the new binary and prefix `revised`. Every comparison uses the same input. The traces, PNGs and temporary profile belong outside source control.
* Run `python3 compare.py /path/to/replays >metrics.csv` with Pillow 11 on the host. Check the box widths and the image pairs visually. Exclude denials, PDFs and controls when taking the destination median. Empty text is unscored. A higher source-selection score is meaningful only when the image candidates are preserved, as in rank 21's separate test.

Keep the original frozen capture for regression checks. On a new day use new ranks with new controls. Separate same-site reposts and threads from external site families before drawing conclusions.
