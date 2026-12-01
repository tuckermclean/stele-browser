//! The page session: one load, any number of width reflows (node H06).
//!
//! A [`Session`] fetches and parses a document ONCE ([`Session::load`]) and
//! keeps everything a later reflow needs: the parsed DOM, the final (possibly
//! redirected) URL, every author sheet source in document order, and the
//! background-image and `<img>` maps. [`Session::reflow`] then re-runs the width-dependent
//! tail of the pipeline (flatten `@media`, cascade, box tree, layout) from
//! that cache. It makes NO request: a resize costs no network, by
//! construction -- nothing on the reflow path calls a fetch function.
//!
//! ## What is kept
//!
//! * Author sheets: each inline `<style>` and each `<link rel=stylesheet>` is
//!   kept as its RAW CSS text plus the link's `media` attribute, in document
//!   order. A reflow re-flattens each at the new width
//!   (`style::parse_and_flatten`, `style::media_attr_matches`), so the sheets
//!   equal what `stylesheets::collect_all_author_sheets` gives at that width
//!   (same `rel` token match, href resolution, non-CSS `Content-Type` skip,
//!   lossy UTF-8, failure skip). One difference: every stylesheet `<link>`
//!   with an href is charged against [`stylesheets::MAX_LINKS`] whatever its
//!   `media`, so the session differs from S08 only on pages with more than
//!   32 stylesheet links. A `<link>` whose
//!   `media` does not match the LOAD width is still fetched (once) so a resize
//!   to a width where it matches needs no request. A stylesheet whose fetch
//!   failed at load stays absent and is never fetched again.
//! * Background images: `bg_images::collect_bg_images` runs at load only, and
//!   the map is reused by every reflow. A background image that failed to
//!   load stays absent. A background image first referenced at ANOTHER width
//!   (e.g. by an `@media` rule that does not match the load width) is not
//!   in the map and stays absent after a resize: a reflow reflows from what
//!   the session holds.
//! * `<img>` images: `images::collect_images` runs at load only (it depends
//!   on the DOM and base URL, not the width) and the map is reused by every
//!   reflow. An `<img>` that failed to load stays absent.
//!
//! ## Duplicated helpers
//!
//! `src/stylesheets.rs` keeps its link helpers private and is not changed by
//! this node, so the small `rel`/`href`/`Content-Type`/`<style>` helpers are
//! duplicated here (same precedent as `stylesheets::style_text`, itself a copy
//! of `style::author::style_text`).

use std::collections::HashMap;
use std::rc::Rc;

use crate::dom::{self, Dom, Element, Node, NodeId};
use crate::fetch::{Request, Response, Url};
use crate::frames;
use crate::img::RgbaImage;
use crate::layout::box_tree::build_box_tree_with_pseudo;
use crate::layout::{self, Size};
use crate::style::{self, cascade, ColorScheme};
use crate::stylesheets::MAX_LINKS;

/// Layout viewport height for the content-driven `--x11` render: tall enough
/// that layout is width-driven (same as `main.rs`'s `HEADLESS_VIEWPORT_HEIGHT`).
const VIEWPORT_HEIGHT: f32 = 100_000.0;

/// Cap on the derived document height (same as `main.rs`'s `MAX_PNG_HEIGHT`).
const MAX_DOC_HEIGHT: u32 = 20_000;

/// The retained, O(1)-in-viewport render state for `--x11`: the fragment list
/// (already produced by layout) plus the bg-image map and document height.
/// Painting is DEFERRED to the caller's band painter -- no whole-document
/// surface is ever allocated (the tall-page doctrine).
pub struct RenderState {
    pub fragments: Vec<layout::Fragment>,
    pub bg_images: HashMap<String, Rc<RgbaImage>>,
    pub doc_height: u32,
}

/// One author sheet source, kept raw so a reflow can re-flatten it per width.
struct SheetSource {
    /// A `<link>`'s `media` attribute (`None` for `<style>` and for no attribute).
    media: Option<String>,
    /// The CSS text; `None` when the `<link>` fetch failed or was skipped at
    /// load (it then stays absent -- never refetched).
    css: Option<String>,
}

/// A loaded page: parsed DOM + final URL + raw sheet sources + bg-image and `<img>` maps.
/// See the module docs.
pub struct Session {
    dom: Dom,
    final_url: Url,
    sheets: Vec<SheetSource>,
    bg_images: HashMap<String, Rc<RgbaImage>>,
    /// The `<img>` map, collected once at load and reused by every reflow.
    images: HashMap<NodeId, Rc<RgbaImage>>,
}

impl Session {
    /// Fetch + parse `url`, fetch its stylesheets, `<img>` and background images once,
    /// and render at `width` CSS px. Total: any failure is a clean `Err`.
    pub fn load(url: &Url, width: u32) -> Result<(Session, RenderState), String> {
        let response = fetch_response(url)?;
        let html = String::from_utf8_lossy(&response.body);
        let dom_tree = dom::parser::parse(&html);
        let final_url = response.final_url;
        // Refuse a frameset before fetching any sheet or image.
        if frames::find_frameset(&dom_tree).is_some() {
            return Err("frameset documents are not supported by --x11".to_string());
        }
        let sheets = collect_sheet_sources(&dom_tree, &final_url);
        let images = crate::images::collect_images(&dom_tree, &final_url);
        let mut session = Session { dom: dom_tree, final_url, sheets, bg_images: HashMap::new(), images };
        // First pass without bg images yields the styles `collect_bg_images`
        // needs; it runs once, here, and the map is kept.
        let (mut state, styles) = session.pipeline(width)?;
        session.bg_images = crate::bg_images::collect_bg_images(&styles, &session.final_url);
        state.bg_images = session.bg_images.clone();
        Ok((session, state))
    }

    /// An empty session (empty document, no sheets, no images) at `final_url`:
    /// the stand-in when an initial load failed. It renders nothing.
    pub fn empty(final_url: Url) -> Session {
        Session { dom: dom::parser::parse(""), final_url, sheets: Vec::new(), bg_images: HashMap::new(), images: HashMap::new() }
    }

    /// Reflow the cached document at `width` CSS px. NO request is made.
    pub fn reflow(&self, width: u32) -> Result<RenderState, String> {
        self.pipeline(width).map(|(state, _)| state)
    }

    /// The shared tail: flatten kept sheets, cascade, box tree, layout, height.
    fn pipeline(&self, width: u32) -> Result<(RenderState, Vec<style::ComputedStyle>), String> {
        let sheets = flatten_sheets(&self.sheets, width as f32);
        render(&self.dom, &sheets, &self.bg_images, &self.images, width)
    }
}

/// Reflow an already-parsed `dom` with NO fetching: only its inline `<style>`
/// sheets apply (`<link>` sheets are not fetched) and there are no background
/// or `<img>` images (`collect_images` fetches, so it is not called). For callers that hold a DOM but no session.
pub fn reflow_dom_inline(dom_tree: &Dom, _final_url: &Url, width: u32) -> Result<RenderState, String> {
    let mut sources = Vec::new();
    for id in style_ids(dom_tree) {
        sources.push(SheetSource { media: None, css: Some(style_text(dom_tree, id)) });
    }
    let sheets = flatten_sheets(&sources, width as f32);
    render(dom_tree, &sheets, &HashMap::new(), &HashMap::new(), width).map(|(state, _)| state)
}

/// Frameset check, cascade, `cascade_pseudo`, box tree (over the given `<img>`
/// map; nothing is fetched here),
/// layout at [`VIEWPORT_HEIGHT`], content-driven height clamped to
/// [`MAX_DOC_HEIGHT`] -- the pipeline `--x11` has always run.
fn render(
    dom_tree: &Dom,
    author_sheets: &[style::Stylesheet],
    bg_images: &HashMap<String, Rc<RgbaImage>>,
    images: &HashMap<NodeId, Rc<RgbaImage>>,
    width: u32,
) -> Result<(RenderState, Vec<style::ComputedStyle>), String> {
    if frames::find_frameset(dom_tree).is_some() {
        return Err("frameset documents are not supported by --x11".to_string());
    }
    // Not `--color-scheme`-aware: the interactive `--x11` path has no
    // `--color-scheme` CLI flag to read (scoped to the `--headless` dump
    // paths only), so the cascade runs with the default light scheme.
    let styles = cascade::cascade(dom_tree, author_sheets);
    let pseudo = cascade::cascade_pseudo(dom_tree, author_sheets, &styles);
    let Some(root) = build_box_tree_with_pseudo(dom_tree, &styles, images, &pseudo) else {
        return Err("empty document (nothing to render)".to_string());
    };
    let fragments = layout::layout(&root, Size { w: width as f32, h: VIEWPORT_HEIGHT });

    let mut content_bottom = 0.0f32;
    for f in &fragments {
        let y = f.rect.origin.y;
        let h = f.rect.size.h;
        if y.is_finite() && h.is_finite() {
            content_bottom = content_bottom.max(y + h);
        }
    }
    let doc_height = if content_bottom.is_finite() && content_bottom > 0.0 {
        (content_bottom.ceil() as u32).clamp(1, MAX_DOC_HEIGHT)
    } else {
        1
    };
    Ok((RenderState { fragments, bg_images: bg_images.clone(), doc_height }, styles))
}

/// Re-flatten every kept source at `width`, applying a link's `media` gate.
fn flatten_sheets(sources: &[SheetSource], width: f32) -> Vec<style::Stylesheet> {
    let mut out = Vec::new();
    for s in sources {
        let Some(css) = &s.css else { continue };
        if let Some(media) = &s.media {
            if !media.trim().is_empty() && !style::media_attr_matches(media, width, ColorScheme::Light) {
                continue;
            }
        }
        out.push(style::parse_and_flatten(css, width, ColorScheme::Light));
    }
    out
}

/// Walk `dom_tree` in document order (explicit stack, as
/// `collect_all_author_sheets` does) and keep each `<style>`'s text and each
/// stylesheet `<link>`'s fetched CSS, fetching every link once. At most
/// [`MAX_LINKS`] links are fetched (a link with `rel=stylesheet` and a
/// non-empty `href` is charged, whatever its `media`).
fn collect_sheet_sources(dom_tree: &Dom, base: &Url) -> Vec<SheetSource> {
    let mut out = Vec::new();
    if dom_tree.is_empty() {
        return out;
    }
    let mut link_fetches = 0usize;
    let mut stack: Vec<NodeId> = vec![dom_tree.root()];
    while let Some(id) = stack.pop() {
        let Node::Element(el) = dom_tree.node(id) else { continue };
        match el.name.as_str() {
            "style" => out.push(SheetSource { media: None, css: Some(style_text(dom_tree, id)) }),
            "link" if is_stylesheet_link(el) => {
                let href = el.attrs.get("href").map(|h| h.trim()).unwrap_or("");
                if !href.is_empty() && link_fetches < MAX_LINKS {
                    link_fetches += 1;
                    out.push(SheetSource { media: el.attrs.get("media").map(|m| m.to_string()), css: fetch_link_css(base, href) });
                }
            }
            _ => {}
        }
        for &child in el.children.iter().rev() {
            stack.push(child);
        }
    }
    out
}

/// Ids of every `<style>` element in document order (fetch-free walk).
fn style_ids(dom_tree: &Dom) -> Vec<NodeId> {
    let mut ids = Vec::new();
    if dom_tree.is_empty() {
        return ids;
    }
    let mut stack: Vec<NodeId> = vec![dom_tree.root()];
    while let Some(id) = stack.pop() {
        let Node::Element(el) = dom_tree.node(id) else { continue };
        if el.name.as_str() == "style" {
            ids.push(id);
        }
        for &child in el.children.iter().rev() {
            stack.push(child);
        }
    }
    ids
}

// The helpers below are duplicated from `stylesheets.rs` (private there; that
// file is not changed by this node).

/// Does this `<link>`'s `rel` name a stylesheet? Case-insensitive token match.
fn is_stylesheet_link(el: &Element) -> bool {
    match el.attrs.get("rel") {
        Some(rel) => rel.split_ascii_whitespace().any(|tok| tok.eq_ignore_ascii_case("stylesheet")),
        None => false,
    }
}

/// Resolve `href` against `base`, fetch it, return the body as lossy UTF-8
/// CSS; `None` on a failure or a present non-CSS `Content-Type`.
fn fetch_link_css(base: &Url, href: &str) -> Option<String> {
    let url = base.resolve(href);
    let response = fetch_response(&url).ok()?;
    if let Some(content_type) = response.header("content-type") {
        if !content_type.to_ascii_lowercase().contains("css") {
            return None;
        }
    }
    Some(String::from_utf8_lossy(&response.body).into_owned())
}

fn fetch_response(url: &Url) -> Result<Response, String> {
    crate::fetch::fetch(&Request::get(url.clone())).map_err(crate::fetch::err_to_string)
}

/// Concatenate a `<style>` element's direct `Text` children.
fn style_text(dom_tree: &Dom, style_id: NodeId) -> String {
    let mut css = String::new();
    if let Node::Element(el) = dom_tree.node(style_id) {
        for &child in &el.children {
            if let Node::Text(t) = dom_tree.node(child) {
                css.push_str(t);
            }
        }
    }
    css
}
