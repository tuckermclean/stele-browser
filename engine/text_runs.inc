/* SPDX-License-Identifier: GPL-3.0-or-later
 * Append to Lodestone core/engine.c. Borrow the active document exactly while
 * its Rust owner holds the single-document lease. The callback must not unwind,
 * reenter the engine, mutate or release the view, or retain either pointer.
 * Text is a byte slice, not NUL terminated. href is a nullable borrowed C string.
 * Positions are document CSS pixels; colors are 0xRRGGBB, bg=-1 if indeterminate.
 */
#include <limits.h>

typedef void (*stele_run_fn)(void *, const char *, size_t, int, int, unsigned, int, const char *);

typedef struct {
    stele_run_fn visit;
    void *ctx;
    size_t bytes, runs, work, url_bytes;
    GArray *lines;
    int terminal;
    void (*rule)(void *, size_t, int, int, unsigned, unsigned);
} stele_walk;

static int stele_blend(int under, unsigned r, unsigned g, unsigned b, unsigned a)
{
    if (!a) return under;
    if (a < 255 && under < 0) return -1;
    unsigned inv = 255 - a;
    return (int)(((r*a + ((under >> 16) & 255)*inv + 127)/255 << 16) |
                 ((g*a + ((under >> 8) & 255)*inv + 127)/255 << 8) |
                  (b*a + (under & 255)*inv + 127)/255);
}

static int stele_color(const ns_style *s, ns_css_prop prop, int fallback, int under)
{
    const ns_css_value *v = s ? ns_style_get(s, prop) : NULL;
    if (!v || v->kind != NS_CSS_V_COLOR) return fallback;
    return stele_blend(under, v->u.color.r, v->u.color.g, v->u.color.b, v->u.color.a);
}

/* Split at the next span boundary without overflow on a malformed byte range. */
static int stele_covers(size_t at, size_t *end, size_t start, size_t len)
{
    if (start >= *end || !len) return 0;
    if (start > at) { *end = start; return 0; }
    if (at - start >= len) return 0;
    if (len < *end - start) *end = start + len;
    return 1;
}

static int stele_coord(double value)
{
    return !isfinite(value) ? 0 : (int)round(fmax(-1e7, fmin(1e7, value)));
}

static void stele_inline(stele_walk *walk, ns_box *b, double dx, double dy,
                         const ns_style *style, int bg, const char *anchor)
{
    if (!b->text || !*b->text || !ns_paint_box_paints_itself(b)) return;
    size_t n = strnlen(b->text, walk->bytes + 1);
    if (n > walk->bytes || n > INT_MAX) return;
    walk->bytes -= n;
    /* The public geometry helper builds/retains the exact paint layout, even
     * for rows below the viewport. Release only caches we populated ourselves. */
    int borrowed = b->paint_layout != NULL;
    g_array_set_size(walk->lines, 0);
    ns_paint_inline_line_extents(b, walk->lines);
    NsPangoLayout *layout = b->paint_layout;
    if (!layout) return;
    double ox = dx + b->x + fmin(0.0, ns_text_indent_px(style, b->content_width));
    int lines = ns_pango_layout_get_line_count(layout);
    for (int i = 0; i < lines && walk->runs && walk->work; ++i) {
        NsPangoLayoutLine *line = ns_pango_layout_get_line_readonly(layout, i);
        if (!line || line->start_index < 0 || line->length <= 0) continue;
        size_t pos = (size_t)line->start_index;
        if (pos >= n || (size_t)line->length > n - pos) continue;
        size_t limit = pos + (size_t)line->length;
        const ns_style *first = !i && style && b->parent &&
            b->parent->first_child == b ? style->first_line : NULL;
        while (pos < limit && walk->runs) {
            size_t cost = 1 + (b->attrs ? b->attrs->len : 0) + (b->links ? b->links->len : 0);
            if (cost > walk->work) { walk->work = 0; break; }
            walk->work -= cost;
            size_t end = limit;
            const char *href = anchor;
            const ns_inline_attr *ink = NULL, *fill = NULL;
            double rise = 0;
            for (guint j = 0; b->links && j < b->links->len; ++j) {
                const ns_link_range *r = &g_array_index(b->links, ns_link_range, j);
                if (stele_covers(pos, &end, r->start, r->len)) href = r->href;
            }
            for (guint j = 0; b->attrs && j < b->attrs->len; ++j) {
                const ns_inline_attr *a = &g_array_index(b->attrs, ns_inline_attr, j);
                if (a->kind != NS_INLINE_COLOR && a->kind != NS_INLINE_BG_COLOR &&
                    a->kind != NS_INLINE_RISE) continue;
                if (!stele_covers(pos, &end, a->start, a->len)) continue;
                if (a->kind == NS_INLINE_COLOR) ink = a;
                if (a->kind == NS_INLINE_BG_COLOR) fill = a;
                if (a->kind == NS_INLINE_RISE) rise = a->rise_px;
            }
            while (end < limit && ((unsigned char)b->text[end] & 0xc0) == 0x80) ++end;
            /* Start a fresh run after an inline replaced object. Its painted
             * size, not the UTF-8 placeholder's character count, determines
             * where the next word begins. */
            if (walk->terminal && end > pos) {
                const char *object = memchr(b->text + pos, 0xef, end - pos);
                while (object && (size_t)(b->text + end - object) >= 3) {
                    if (memcmp(object, "\xef\xbf\xbc", 3) == 0) {
                        end = object - b->text + 3;
                        break;
                    }
                    ++object;
                    object = memchr(object, 0xef, b->text + end - object);
                }
            }
            int paper = fill ? stele_blend(bg, fill->r, fill->g, fill->b, fill->a) : bg;
            paper = stele_color(first, NS_CSS_BACKGROUND_COLOR, paper, paper);
            int fg = ink ? stele_blend(paper, ink->r, ink->g, ink->b, ink->a)
                         : stele_color(style, NS_CSS_COLOR, 0x121212, paper);
            fg = stele_color(first, NS_CSS_COLOR, fg, paper);
            if (fg < 0) { fg = 0x121212; paper = -1; }
            NsPangoRectangle p;
            ns_pango_layout_index_to_pos(layout, (int)pos, &p);
            double x = ox + p.x / (double)NS_PANGO_SCALE;
            double y = dy + (walk->lines->len / 2 > (unsigned)i ?
                g_array_index(walk->lines, double, i * 2) :
                b->y + p.y / (double)NS_PANGO_SCALE) - rise;
            /* Repeated rows may share one large href. Bound the total
             * copied by the host as well as the size of each C string. */
            // Outside markers are painted separately from the inline text.
            // Ask the painter for the actual ordinal (including start/value
            // and nested numbering). Inside markers are already in b->text.
            if (walk->terminal && i == 0 && pos == (size_t)line->start_index &&
                b->parent && b->parent->first_child == b && b->parent->dom &&
                ns_node_is_tag(b->parent->dom, NS_TAG_LI) &&
                !ns_paint_li_is_inside(b->parent->style) && walk->runs > 1) {
                char label[64] = {0};
                if (ns_paint_li_marker_text(b->parent->dom, b->parent->style, label, sizeof(label))
                    && label[0] && strlen(label) <= walk->bytes) {
                    const char *text = !strcmp(label, "\xe2\x80\xa2 ") ? "* " : label;
                    size_t bytes = strlen(text);
                    walk->bytes -= bytes;
                    walk->runs--;
                    /* An outside marker occupies its own gutter. Align the
                     * label to the next full column of its font strike. */
                    extern unsigned stele_grid_line_height(double);
                    double em = b->parent->style
                        ? ns_css_length_or(ns_style_get(b->parent->style, NS_CSS_FONT_SIZE), 16) : 16;
                    double advance = stele_grid_line_height(em) / 2.0;
                    walk->visit(walk->ctx, text, bytes, stele_coord(x), stele_coord(y),
                                (unsigned)fg, paper, NULL);
                    x += g_utf8_strlen(text, bytes) * advance;
                }
            }
            if (href) {
                size_t size = strnlen(href, 4097);
                if (size > 4096 || size > walk->url_bytes) href = NULL;
                else walk->url_bytes -= size;
            }
            walk->runs--;
            walk->visit(walk->ctx, b->text + pos, end - pos, stele_coord(x), stele_coord(y),
                        (unsigned)fg, paper, href);
            pos = end;
        }
    }
    if (!borrowed) {
        ns_pango_layout_unref(layout);
        b->paint_layout = NULL;
    }
}

static void stele_walk_box(stele_walk *walk, ns_box *b, double dx, double dy,
                           const ns_style *inherited, int bg, const char *href, unsigned depth)
{
    if (!b || depth > 512 || !walk->work || !walk->runs) return;
    walk->work--;
    const ns_style *s = b->style;
    if (s) {
        if (ns_css_keyword_is(ns_style_get(s, NS_CSS_CONTENT_VISIBILITY), "hidden")) return;
        const ns_css_value *opacity = ns_style_get(s, NS_CSS_OPACITY);
        if (opacity && ns_css_length_or(opacity, 1.0) <= 0) return;
        bg = stele_color(s, NS_CSS_BACKGROUND_COLOR, bg, bg);
        if (is_effect(ns_style_get(s, NS_CSS_BACKGROUND_IMAGE))) bg = -1;
    }
    /* Project the actual border boxes, including row/column spans. */
    if (walk->rule && ns_paint_box_paints_itself(b)) {
        int hr = b->dom && ns_node_is_tag(b->dom, NS_TAG_HR);
        if (hr || b->kind == NS_BOX_TABLE_CELL || b->kind == NS_BOX_TABLE) {
            unsigned edges = (b->border.top >= 1) | ((b->border.right >= 1) << 1)
                | ((b->border.bottom >= 1) << 2) | ((b->border.left >= 1) << 3);
            /* Collapsed cell edges are shared; recover the four sides
             * from the declared style in addition to layout's winning edges. */
            double width = ns_box_border_width(b);
            if (s && b->kind == NS_BOX_TABLE_CELL) {
                const ns_box *table = b->parent;
                while (table && table->kind != NS_BOX_TABLE) table = table->parent;
                if (table && table->style &&
                    ns_css_keyword_is(ns_style_get(table->style, NS_CSS_BORDER_COLLAPSE), "collapse"))
                {
                    edges |= 16;
                    /* Layout zeroes the losing side after computing column
                     * origins. Include that shared edge before rounding to
                     * grid columns, even on a spanning cell. */
                    if (b->border.right == 0 &&
                        ns_css_keyword_is(ns_style_get(s, NS_CSS_BORDER_RIGHT_STYLE), "solid"))
                        width += ns_css_length_or(ns_style_get(s, NS_CSS_BORDER_RIGHT_WIDTH), 0);
                }
                const ns_css_prop sides[] = { NS_CSS_BORDER_TOP_STYLE, NS_CSS_BORDER_RIGHT_STYLE,
                    NS_CSS_BORDER_BOTTOM_STYLE, NS_CSS_BORDER_LEFT_STYLE };
                for (unsigned k = 0; k < 4; k++)
                    if (ns_css_keyword_is(ns_style_get(s, sides[k]), "solid")) edges |= 1u << k;
            }
            if ((edges & 15) && (!hr || (edges & 1))) {
                walk->runs--;
                walk->rule(walk->ctx, hr ? 1 : edges,
                    stele_coord(dx + b->x + b->margin.left),
                    stele_coord(dy + b->y + b->margin.top),
                    stele_coord(width), stele_coord(ns_box_border_height(b)));
                if (!walk->runs) return;
            }
        }
    }
    // Controls have a separate projection. Their terminal labels replace
    // native text, so never emit their painted captions a second time.
    if (b->dom && (ns_node_is_tag(b->dom, NS_TAG_INPUT) ||
                   ns_node_is_tag(b->dom, NS_TAG_SELECT) ||
                   ns_node_is_tag(b->dom, NS_TAG_BUTTON) ||
                   ns_node_is_tag(b->dom, NS_TAG_TEXTAREA))) return;
    if (b->dom && ns_node_is_tag(b->dom, NS_TAG_A)) href = ns_element_get_attr(b->dom, "href");
    if (b->kind == NS_BOX_INLINE) stele_inline(walk, b, dx, dy, s ? s : inherited, bg, href);
    dx -= b->scroll_x;
    dy -= b->scroll_y;
    for (ns_box *c = b->first_child; c && walk->work && walk->runs; c = c->next_sibling)
        stele_walk_box(walk, c, dx, dy, s ? s : inherited, bg, href, depth + 1);
    for (guint i = 0; b->inline_atomics && i < b->inline_atomics->len && walk->work && walk->runs; ++i) {
        const ns_inline_atomic *a = &g_array_index(b->inline_atomics, ns_inline_atomic, i);
        if (a->box)
            stele_walk_box(walk, a->box, dx + b->x + a->owner_offset_x - a->box->x,
                           dy + b->y + a->owner_offset_y - a->box->y, s ? s : inherited,
                           bg, href, depth + 1);
    }
}

void stele_text_runs(void (*visit)(void *context, const char *text, size_t len,
                     int x, int y, unsigned fg, int bg, const char *href), void *context, int terminal,
                     void (*rule)(void *, size_t, int, int, unsigned, unsigned))
{
    if (!active || !active->root || !visit) return;
    stele_walk walk = { visit, context, HTML_CAP, 131072, 16u << 20, HTML_CAP,
                        g_array_new(FALSE, FALSE, sizeof(double)), terminal, rule };
    if (terminal) ns_paint_list_ordinals_begin();
    stele_walk_box(&walk, active->root, 0, 0, NULL, 0xffffff, NULL, 0);
    if (terminal) ns_paint_list_ordinals_end();
    g_array_free(walk.lines, TRUE);
}

// Index in document order, including disabled controls and controls with
// display:none. As in lode_next, input[type=hidden] has no slot.
void stele_controls(void (*visit)(void *, size_t, int, int, unsigned, unsigned), void *context)
{
    if (!active || !active->root || !visit) return;
    size_t index = 0;
    for (const ns_node *n = lode_next(active, NULL); n && index < 16384;
         n = lode_next(active, n), ++index) {
        int rect[4];
        if (lode_control_rect(active, n, 0, rect)
            && rect[2] > 0 && rect[3] > 0)
            visit(context, index, stele_coord((double)rect[0] + active->scroll_x),
                  rect[1], (unsigned)rect[2], (unsigned)rect[3]);
    }
}

// The interactive scroll extent includes one viewport of empty space for
// short pages. A full-page dump needs the bottom of the actual boxes.
unsigned stele_content_height(void)
{
    if (!active || !active->root) return 1;
    double bottom = ns_box_max_bottom(active->root, 0.0);
    if (!isfinite(bottom) || bottom <= 0) return 1;
    return (unsigned)fmin(active->doc_height, ceil(bottom));
}
