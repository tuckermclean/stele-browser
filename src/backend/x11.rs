//! Stele's side of the `--x11` shell (packet/x11, rebuilt on protolith by
//! R07): the logic that is about Stele's page and chrome rather than about
//! the X11 wire. The X11 client itself -- connection setup, authentication,
//! window creation, `PutImage` presentation, the scroll blit, keyboard
//! decoding and the event stream -- is `protolith::x11`, driven from
//! `run_x11` in `src/main.rs`; nothing here speaks the protocol.
//!
//! What stays:
//!
//! - [`XIntent`] / [`EditIntent`]: the transport-independent intents
//!   `classify_x11_intent` (in `main.rs`) turns protolith's events into.
//! - [`coalesce`]: folds a drained batch of intents (adjacent scrolls sum,
//!   adjacent exposes union, only the last resize survives) -- the
//!   responsiveness contract of the event loop. Pure and unit-tested.
//! - [`hit_test_pixel`]: resolves a document-space point to the `href` of
//!   the link or image-map area under it. Image maps are hit-tested here.
//!
//! Every function is pure and panic-free, tested below with synthetic
//! values; there is no socket and no X server in this file.

use crate::layout::{Fragment, Interactive};

/// A folded, transport-level intent — the output of coalescing a drained
/// event batch. The `run_x11` loop maps each `XIntent` onto the existing
/// scroll/navigate/repaint decisions. (`Navigate` is NOT here — a click's
/// hit-test happens loop-side against the fragment stream.)
///
/// `Expose` is no longer produced by `classify_x11_intent`: protolith keeps
/// each window's last frame and repaints exposed areas itself, so the loop
/// never sees a redraw event. The variant stays because [`coalesce`]'s
/// damage-union rule is Stele's logic and is unit-tested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XIntent {
    ScrollBy(i32),
    Resize { w: u16, h: u16 },
    Expose { x: u16, y: u16, w: u16, h: u16 },
    Click { x: i16, y: i16 },
    Reload,
    Quit,
    /// `packet/chrome-address-edit`: an address-bar edit op, produced only
    /// while the address field is focused (see `classify_x11_intent`'s
    /// `address_focused` parameter) — carries no chrome/focus state itself,
    /// just which [`EditIntent`] to apply.
    Edit(EditIntent),
}

/// One address-bar edit operation — the focused-address-bar counterpart to
/// every other `XIntent` variant above, kept as its own enum (rather than
/// flattening into `XIntent` directly) so `classify_x11_intent`'s focused
/// vs. unfocused `KeyPress` branches stay easy to read side by side (design
/// doc §3). `run_x11`'s `AddressEdit` is where each of these actually
/// mutates state; this enum only carries the classified intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditIntent {
    Insert(char),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Commit,
    Cancel,
}

/// Fold a classified batch: adjacent `ScrollBy` sum into one; adjacent
/// `Expose` union into one bounding box; all but the LAST `Resize` are
/// dropped; `Click`/`Reload`/`Quit` pass through in order (and break scroll/
/// expose runs). Pure — the responsiveness contract lives here.
pub fn coalesce(intents: Vec<XIntent>) -> Vec<XIntent> {
    // Drop every Resize except the last (a resize supersedes earlier sizes).
    let last_resize_idx = intents
        .iter()
        .rposition(|i| matches!(i, XIntent::Resize { .. }));
    let filtered = intents.into_iter().enumerate().filter(move |(idx, i)| {
        !matches!(i, XIntent::Resize { .. }) || Some(*idx) == last_resize_idx
    });

    let mut out: Vec<XIntent> = Vec::new();
    for (_, intent) in filtered {
        match (out.last_mut(), intent) {
            (Some(XIntent::ScrollBy(acc)), XIntent::ScrollBy(d)) => {
                *acc = acc.saturating_add(d);
            }
            (
                Some(XIntent::Expose { x, y, w, h }),
                XIntent::Expose { x: nx, y: ny, w: nw, h: nh },
            ) => {
                let x0 = (*x).min(nx);
                let y0 = (*y).min(ny);
                let x1 = (*x).saturating_add(*w).max(nx.saturating_add(nw));
                let y1 = (*y).saturating_add(*h).max(ny.saturating_add(nh));
                *x = x0;
                *y = y0;
                *w = x1.saturating_sub(x0);
                *h = y1.saturating_sub(y0);
            }
            (_, other) => out.push(other),
        }
    }
    out
}

// =========================================================================
// Pixel hit-test
// =========================================================================

/// Find the `href` of the topmost interactive fragment (an `Interactive::
/// Link`, whole-fragment-rect match, or an `Interactive::ImageMap` whose
/// `image_map::hit_test_scaled` resolves an `<area href>` under the point)
/// whose region contains document-space point `(x, y)` (document space:
/// unscrolled — the caller adds the current scroll offset to the
/// window-space click before calling this, exactly like `backend::fb`'s
/// callers add nothing because fb has no scroll). "Topmost" = LAST matching
/// fragment in paint order (later-painted fragments sit visually on top of
/// earlier ones, same convention `raster::paint` already paints in) — for
/// the common case of non-overlapping interactive regions this is just
/// "the" match either way.
///
/// An `Interactive::ImageMap` fragment whose `hit_test_scaled` DOES resolve
/// an area, but that area is `nohref` (`Area::href` is `None` — a
/// documented dead zone, see `image_map::Area`'s doc comment), does NOT
/// overwrite an earlier match: it simply contributes nothing, same as a
/// fragment the point misses entirely.
///
/// `None` when nothing under the point is interactive at all (including
/// when `fragments` is empty).
pub fn hit_test_pixel(fragments: &[Fragment], x: f32, y: f32) -> Option<String> {
    let mut found: Option<String> = None;
    for f in fragments {
        match &f.interactive {
            Some(Interactive::Link { href }) => {
                let r = f.rect;
                let within_x = x >= r.origin.x && x < r.origin.x + r.size.w;
                let within_y = y >= r.origin.y && y < r.origin.y + r.size.h;
                if within_x && within_y {
                    found = Some(href.to_string());
                }
            }
            Some(Interactive::ImageMap { areas, natural }) => {
                if let Some(area) = crate::layout::image_map::hit_test_scaled(areas, *natural, f.rect, x, y) {
                    if let Some(href) = &area.href {
                        found = Some(href.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    found
}

// =========================================================================
// Tests -- `coalesce` and `hit_test_pixel`, driven by synthetic values.
// =========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Point, Rect, Size};

    // -------------------------------------------------------------- coalesce

    #[test]
    fn coalesce_sums_a_wheel_storm_into_one_scroll() {
        let batch = vec![XIntent::ScrollBy(60); 50];
        assert_eq!(coalesce(batch), vec![XIntent::ScrollBy(3000)]);
    }

    #[test]
    fn coalesce_preserves_click_order_between_scroll_runs() {
        let batch = vec![
            XIntent::ScrollBy(60), XIntent::ScrollBy(60),
            XIntent::Click { x: 10, y: 20 },
            XIntent::ScrollBy(-60), XIntent::ScrollBy(-60),
        ];
        assert_eq!(
            coalesce(batch),
            vec![XIntent::ScrollBy(120), XIntent::Click { x: 10, y: 20 }, XIntent::ScrollBy(-120)]
        );
    }

    #[test]
    fn coalesce_keeps_only_the_last_resize() {
        let batch = vec![
            XIntent::Resize { w: 800, h: 600 },
            XIntent::Resize { w: 900, h: 650 },
            XIntent::Resize { w: 1024, h: 768 },
        ];
        assert_eq!(coalesce(batch), vec![XIntent::Resize { w: 1024, h: 768 }]);
    }

    #[test]
    fn coalesce_unions_an_expose_series() {
        let batch = vec![
            XIntent::Expose { x: 10, y: 10, w: 20, h: 20 }, // covers (10,10)-(30,30)
            XIntent::Expose { x: 50, y: 5,  w: 10, h: 40 }, // covers (50,5)-(60,45)
        ];
        // Union bounding box: x 10..60, y 5..45 => x=10,y=5,w=50,h=40.
        assert_eq!(coalesce(batch), vec![XIntent::Expose { x: 10, y: 5, w: 50, h: 40 }]);
    }

    #[test]
    fn coalesce_expose_union_saturates_on_huge_coords_no_panic() {
        // A hostile/buggy server could send Expose coords whose x+w overflows
        // u16; the union must saturate, not panic (totality).
        let batch = vec![
            XIntent::Expose { x: 60000, y: 60000, w: 60000, h: 60000 },
            XIntent::Expose { x: 0, y: 0, w: 10, h: 10 },
        ];
        let out = coalesce(batch);
        assert_eq!(out, vec![XIntent::Expose { x: 0, y: 0, w: 65535, h: 65535 }]);
    }

    #[test]
    fn coalesce_scroll_run_then_quit_passes_quit_through() {
        let batch = vec![XIntent::ScrollBy(60), XIntent::ScrollBy(60), XIntent::Quit];
        assert_eq!(coalesce(batch), vec![XIntent::ScrollBy(120), XIntent::Quit]);
    }

    // --------------------------------------------------------- hit_test_pixel

    fn link_fragment(x: f32, y: f32, w: f32, h: f32, href: &str) -> Fragment {
        Fragment {
            rect: Rect { origin: Point { x, y }, size: Size { w, h } },
            kind: crate::layout::FragmentKind::Box { style: crate::style::ComputedStyle::default() },
            interactive: Some(Interactive::Link { href: href.into() }), clip: None, id: None, is_fixed: false,
        }
    }

    fn plain_fragment(x: f32, y: f32, w: f32, h: f32) -> Fragment {
        Fragment {
            rect: Rect { origin: Point { x, y }, size: Size { w, h } },
            kind: crate::layout::FragmentKind::Box { style: crate::style::ComputedStyle::default() },
            interactive: None, clip: None, id: None, is_fixed: false,
        }
    }

    #[test]
    fn hit_test_pixel_inside_link_rect_returns_href() {
        let fragments = vec![plain_fragment(0.0, 0.0, 800.0, 20.0), link_fragment(10.0, 30.0, 100.0, 20.0, "/about")];
        assert_eq!(hit_test_pixel(&fragments, 50.0, 40.0), Some("/about".to_string()));
    }

    #[test]
    fn hit_test_pixel_outside_link_rect_returns_none() {
        let fragments = vec![link_fragment(10.0, 30.0, 100.0, 20.0, "/about")];
        assert_eq!(hit_test_pixel(&fragments, 5.0, 40.0), None); // left of rect
        assert_eq!(hit_test_pixel(&fragments, 50.0, 60.0), None); // below rect
        assert_eq!(hit_test_pixel(&fragments, 200.0, 40.0), None); // right of rect
    }

    #[test]
    fn hit_test_pixel_on_rect_edges() {
        let fragments = vec![link_fragment(10.0, 30.0, 100.0, 20.0, "/edge")];
        assert_eq!(hit_test_pixel(&fragments, 10.0, 30.0), Some("/edge".to_string())); // top-left inclusive
        assert_eq!(hit_test_pixel(&fragments, 109.9, 49.9), Some("/edge".to_string())); // just inside bottom-right
        assert_eq!(hit_test_pixel(&fragments, 110.0, 30.0), None); // right edge exclusive
        assert_eq!(hit_test_pixel(&fragments, 10.0, 50.0), None); // bottom edge exclusive
    }

    #[test]
    fn hit_test_pixel_no_interactive_fragments_returns_none() {
        let fragments = vec![plain_fragment(0.0, 0.0, 100.0, 100.0)];
        assert_eq!(hit_test_pixel(&fragments, 50.0, 50.0), None);
    }

    #[test]
    fn hit_test_pixel_overlapping_links_returns_the_topmost_paint_order() {
        // Later fragment (painted on top) wins when both rects overlap the
        // click point.
        let fragments = vec![link_fragment(0.0, 0.0, 100.0, 100.0, "/behind"), link_fragment(0.0, 0.0, 100.0, 100.0, "/front")];
        assert_eq!(hit_test_pixel(&fragments, 50.0, 50.0), Some("/front".to_string()));
    }

    #[test]
    fn hit_test_pixel_empty_fragments_returns_none() {
        assert_eq!(hit_test_pixel(&[], 0.0, 0.0), None);
    }

    // --------------------------------------------------- image-map hit_test_pixel

    fn image_map_fragment(x: f32, y: f32, w: f32, h: f32, natural: crate::layout::Size, areas: Vec<crate::layout::image_map::Area>) -> Fragment {
        Fragment {
            rect: Rect { origin: Point { x, y }, size: Size { w, h } },
            kind: crate::layout::FragmentKind::Box { style: crate::style::ComputedStyle::default() },
            interactive: Some(Interactive::ImageMap { areas: areas.into(), natural }),
            clip: None,
            id: None,
            is_fixed: false,
        }
    }

    fn rect_area(coords: [f32; 4], href: &str) -> crate::layout::image_map::Area {
        crate::layout::image_map::parse_area(Some("rect"), Some(&format!("{},{},{},{}", coords[0], coords[1], coords[2], coords[3])), Some(href)).unwrap()
    }

    #[test]
    fn hit_test_pixel_resolves_image_map_area_with_natural_to_rendered_scaling() {
        // 16x16 natural image, rendered at 48x16 (3x horizontal scale),
        // origin offset at (100, 200) -- exercises both the scale AND the
        // fragment-origin offset in one shot.
        let natural = crate::layout::Size { w: 16.0, h: 16.0 };
        let areas = vec![rect_area([0.0, 0.0, 8.0, 16.0], "/left")];
        let fragments = vec![image_map_fragment(100.0, 200.0, 48.0, 16.0, natural, areas)];
        // Rendered-space (120, 208): local (20, 8) -> natural (20/48*16, 8) ≈ (6.67, 8) -> inside [0,8]x[0,16].
        assert_eq!(hit_test_pixel(&fragments, 120.0, 208.0), Some("/left".to_string()));
        // Rendered-space (140, 208): local (40, 8) -> natural ≈ (13.3, 8) -> outside [0,8].
        assert_eq!(hit_test_pixel(&fragments, 140.0, 208.0), None);
    }

    #[test]
    fn hit_test_pixel_image_map_nohref_area_does_not_navigate() {
        let natural = crate::layout::Size { w: 10.0, h: 10.0 };
        let area = crate::layout::image_map::parse_area(Some("rect"), Some("0,0,10,10"), None).unwrap();
        let fragments = vec![image_map_fragment(0.0, 0.0, 10.0, 10.0, natural, vec![area])];
        assert_eq!(hit_test_pixel(&fragments, 5.0, 5.0), None);
    }

    #[test]
    fn hit_test_pixel_image_map_over_a_link_the_topmost_fragment_wins() {
        let natural = crate::layout::Size { w: 10.0, h: 10.0 };
        let areas = vec![rect_area([0.0, 0.0, 10.0, 10.0], "/on-top")];
        let fragments = vec![link_fragment(0.0, 0.0, 10.0, 10.0, "/behind"), image_map_fragment(0.0, 0.0, 10.0, 10.0, natural, areas)];
        assert_eq!(hit_test_pixel(&fragments, 5.0, 5.0), Some("/on-top".to_string()));
    }

    #[test]
    fn hit_test_pixel_image_map_zero_size_fragment_does_not_panic() {
        let natural = crate::layout::Size { w: 10.0, h: 10.0 };
        let areas = vec![rect_area([0.0, 0.0, 10.0, 10.0], "/x")];
        let fragments = vec![image_map_fragment(0.0, 0.0, 0.0, 0.0, natural, areas)];
        assert_eq!(hit_test_pixel(&fragments, 0.0, 0.0), None);
    }
}
