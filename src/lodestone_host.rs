//! Stele owns navigation and resource policy. Lodestone sees bytes and URLs.
use crate::fetch::{self, http1::Http1Client, Fetch, Method, Request, Response, Url};
pub use lodestone::projection::{control_boxes, text_runs, TextRun};
use lodestone::{Asset, Directory, Document, Kind, Loader, Submission, View, Viewport};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

// Concurrent one-shot renders (e.g. independent framebuffer callers) share
// Lodestone's process-wide document lease. Drop the view before the guard.
pub fn render_guard() -> std::sync::MutexGuard<'static, ()> {
    static RENDER: std::sync::Mutex<()> = std::sync::Mutex::new(());
    RENDER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Cookie state belongs to this browser session, across document replacements.
#[derive(Default, Clone)]
pub struct Session {
    no_bg_images: bool,
    http: Rc<RefCell<Http1Client>>,
}

pub fn open(source: &str, width: u32, height: u32) -> Result<View<'static>, String> {
    open_opts(source, width, height, false)
}

pub fn open_opts(
    source: &str,
    width: u32,
    height: u32,
    no_bg_images: bool,
) -> Result<View<'static>, String> {
    open_with_source(source, width, height, no_bg_images, |_| Ok(()))
}

/// Expose the fetched document once to optional CLI diagnostics before it
/// moves into the engine. This keeps remote loads and cookie effects singular.
pub fn open_with_source(
    source: &str,
    width: u32,
    height: u32,
    no_bg_images: bool,
    inspect: impl FnOnce(&[u8]) -> Result<(), String>,
) -> Result<View<'static>, String> {
    Session {
        no_bg_images,
        ..Session::default()
    }
    .open_file_or_url(source, width, height, false, inspect)
}

pub fn open_framebuffer(
    source: &str,
    width: u32,
    height: u32,
    no_bg_images: bool,
) -> Result<View<'static>, String> {
    Session {
        no_bg_images,
        ..Session::default()
    }
    .open_file_or_url(source, width, height, true, |_| Ok(()))
}

/// Use the same embedded type strikes for document layout and framebuffer
/// paint. Lodestone owns shaping, placement and compositing of these masks.
fn page_fonts() -> lodestone::PageFonts {
    use crate::style::computed::FontWeight;
    use crate::text::{Metrics, TerminusFont};
    lodestone::PageFonts::bitmap(
        |px| TerminusFont::new().line_height(px) as u32,
        |ch, px, bold| {
            let weight = if bold {
                FontWeight::Bold
            } else {
                FontWeight::Normal
            };
            // Use Stele's shared substitutions for typography outside the
            // embedded repertoire. Place each replacement cell in the same
            // mask so Lodestone can measure and paint the identical advance.
            let font = TerminusFont::new();
            let mut buf = [0; 4];
            let label = match ch {
                ' '..='~' | '\u{a0}'..='\u{ff}' => ch.encode_utf8(&mut buf) as &str,
                _ => crate::text::translit::transliterate(ch).unwrap_or(""),
            };
            let mut rows = [0u64; 32];
            let mut width = 0;
            for c in label.chars().take(3) {
                let glyph = font.glyph(c, weight, px);
                for (dst, row) in rows.iter_mut().zip(glyph.rows) {
                    *dst |= u64::from(row) << width;
                }
                width += glyph.cell_w;
            }
            let glyph = font.glyph(' ', weight, px);
            lodestone::fonts::Strike {
                width,
                height: glyph.cell_h,
                ascent: glyph.ascent,
                rows,
            }
        },
    )
}

impl Session {
    pub fn open(&self, source: &str, width: u32, height: u32) -> Result<View<'static>, String> {
        self.open_file_or_url(source, width, height, false, |_| Ok(()))
    }

    fn open_file_or_url(
        &self,
        source: &str,
        width: u32,
        height: u32,
        framebuffer: bool,
        inspect: impl FnOnce(&[u8]) -> Result<(), String>,
    ) -> Result<View<'static>, String> {
        let url = Url::new(source);
        let url = if url.scheme().is_empty() {
            let path = std::path::absolute(source).map_err(|e| e.to_string())?;
            Url::new(format!("file://{}", path.display()))
        } else {
            url
        };
        let response = self.request(&Request::get(url))?;
        inspect(&response.body)?;
        if framebuffer {
            let dom = crate::dom::parser::parse(&String::from_utf8_lossy(&response.body));
            if crate::frames::find_frameset(&dom).is_some() {
                return Err("frameset documents are not supported by --render-fb".into());
            }
        }
        self.fixed_response(response, width, height, page_fonts())
    }

    pub fn open_request(
        &self,
        req: &Request,
        width: u32,
        height: u32,
    ) -> Result<View<'static>, String> {
        self.open_response(self.request(req)?, width, height, page_fonts())
    }

    /// The window worker creates the session and keeps all I/O on its side.
    pub fn request(&self, req: &Request) -> Result<Response, String> {
        match req.url.scheme().as_str() {
            "http" | "https" => {
                if req.url.as_str().chars().any(char::is_control) {
                    return Err("invalid request URL".into());
                }
                self.http
                    .borrow_mut()
                    .fetch(req)
                    .map_err(fetch::err_to_string)
            }
            "file" => {
                let mut req = req.clone();
                req.url = Url::new(format!("file://{}", req.url.path()));
                fetch::fetch(&req).map_err(fetch::err_to_string)
            }
            _ => fetch::fetch(req).map_err(fetch::err_to_string),
        }
    }

    pub fn check_document(response: &Response) -> Result<(), String> {
        let disposition = response.header("content-disposition").unwrap_or_default();
        if disposition
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .eq_ignore_ascii_case("attachment")
        {
            return Err("attachment requires a download".into());
        }
        Ok(())
    }

    /// The previous live view must be dropped before committing the response.
    pub fn open_response(
        &self,
        response: Response,
        width: u32,
        height: u32,
        fonts: lodestone::PageFonts,
    ) -> Result<View<'static>, String> {
        let document = self.document(response, width, height, fonts)?;
        View::new(document).map_err(|e| e.to_string())
    }

    /// Use a fixed output grid, without interactive scrollbar negotiation.
    pub fn fixed_response(
        &self,
        response: Response,
        width: u32,
        height: u32,
        fonts: lodestone::PageFonts,
    ) -> Result<View<'static>, String> {
        self.document(response, width, height, fonts).map(View::fixed)
    }

    fn document(
        &self,
        response: Response,
        width: u32,
        height: u32,
        fonts: lodestone::PageFonts,
    ) -> Result<Document<'static>, String> {
        Self::check_document(&response)?;
        let base = response.final_url;
        let local = if base.scheme() == "file" {
            let path = Path::new(&base.path())
                .canonicalize()
                .map_err(|e| e.to_string())?;
            let root = path.parent().ok_or("no parent directory")?;
            Some(Directory::new(root).map_err(|e| e.to_string())?)
        } else {
            None
        };
        let loader = Resources {
            session: self.clone(),
            local,
            cache: Vec::new(),
            remaining: 512 * 1024,
        };
        Document::open_with_fonts(
            response.body,
            base.as_str(),
            Viewport::new(width, height),
            loader,
            fonts,
        )
        .map_err(|e| e.to_string())
    }
}

struct Resources {
    session: Session,
    local: Option<Directory>,
    // During a resize Lodestone can ask for the same sheets again. A
    // negative entry also prevents retries of missing assets on reflow.
    cache: Vec<(Kind, String, Option<Asset>)>,
    remaining: usize,
}

impl Loader for Resources {
    fn background_images(&self) -> bool {
        !self.session.no_bg_images
    }

    fn load(&mut self, kind: Kind, url: &str) -> Option<Asset> {
        if let Some((_, _, hit)) = self
            .cache
            .iter()
            .find(|(k, key, _)| *k == kind && key == url)
        {
            return hit.as_ref().map(copy_asset);
        }
        if url.len() > 4096 || (self.cache.len() >= 128 && kind != Kind::Stylesheet) {
            return None;
        }
        let result = self.fetch(kind, url);
        let cost = result.as_ref().map_or(0, |asset| {
            asset.bytes.len() + asset.final_url.len() + asset.mime.as_ref().map_or(0, String::len)
        });
        // A successful fetch must never turn into a negative cache hit on
        // the next cascade. Re-fetch an oversized asset instead of losing CSS.
        if cost > self.remaining || self.cache.len() >= 128 {
            return result;
        }
        self.remaining -= cost;
        let saved = result.as_ref().map(copy_asset);
        self.cache.push((kind, url.to_owned(), saved));
        result
    }
}

fn copy_asset(asset: &Asset) -> Asset {
    Asset {
        bytes: asset.bytes.clone(),
        final_url: asset.final_url.clone(),
        mime: asset.mime.clone(),
    }
}

impl Resources {
    fn fetch(&mut self, kind: Kind, url: &str) -> Option<Asset> {
        let request = Request::get(Url::new(url));
        match request.url.scheme().as_str() {
            "file" => return self.local.as_mut()?.load(kind, url),
            // Http1Client rechecks the network scheme on every redirect.
            "http" | "https" => {}
            _ => return None,
        }
        let response = self.session.request(&request).ok()?;
        if !(200..300).contains(&response.status) {
            return None;
        }
        let mime = response.header("content-type").map(str::to_owned);
        if kind == Kind::Stylesheet
            && mime.as_ref().is_some_and(|mime| {
                !mime
                    .split(';')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .eq_ignore_ascii_case("text/css")
            })
        {
            return None;
        }
        let mut asset = Asset::new(response.final_url.as_str(), response.body);
        asset.mime = mime;
        Some(asset)
    }
}

/// Address bar input is trusted to choose a file. Remote markup cannot.
pub fn follow(base: &str, href: &str) -> Result<Request, String> {
    if href.chars().any(char::is_control) {
        return Err("invalid navigation URL".into());
    }
    let current = Url::new(base);
    let mut target = current.resolve(href);
    if let Some((_, id)) = href.split_once('#') {
        target = Url::new(format!(
            "{}#{id}",
            target.as_str().split('#').next().unwrap_or_default()
        ));
    }
    match target.scheme().as_str() {
        "http" | "https" => Ok(Request::get(target)),
        "file" if current.scheme() == "file" => Ok(Request::get(target)),
        _ => Err("unsupported navigation target".into()),
    }
}

/// Stele's GET form rule replaces the action query; POST keeps it.
pub fn submit(base: &str, form: Submission) -> Result<Request, String> {
    let mut req = follow(base, &form.action)?;
    if form.post {
        if !matches!(req.url.scheme().as_str(), "http" | "https") {
            return Err("POST requires HTTP or HTTPS".into());
        }
        req.method = Method::Post;
        req.headers.push((
            "Content-Type".into(),
            "application/x-www-form-urlencoded".into(),
        ));
        req.body = form.encoded;
    } else {
        // A fragment may itself contain '?'. Replace only the action
        // query and keep the destination anchor after the submitted fields.
        let action = req.url.as_str();
        let (resource, fragment) = action.split_at(action.find('#').unwrap_or(action.len()));
        let mut url = resource.split('?').next().unwrap_or_default().to_owned();
        if !form.encoded.is_empty() {
            url.push('?');
            url.push_str(std::str::from_utf8(&form.encoded).map_err(|_| "invalid form encoding")?);
        }
        url.push_str(fragment);
        req.url = Url::new(url);
        // Isolate GET forms from reuse and retry even after HTTP redirects to HTTPS.
        if matches!(req.url.scheme().as_str(), "http" | "https") {
            req.headers.push(("Connection".into(), "close".into()));
        }
    }
    Ok(req)
}
