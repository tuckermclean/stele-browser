//! Stele owns navigation and resource policy. Lodestone sees bytes and URLs.
use crate::fetch::{self, http1::Http1Client, Fetch, Method, Request, Response, Url};
use lodestone::{Asset, Directory, Document, Kind, Loader, Submission, View, Viewport};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

/// Cookie state belongs to this browser session, across document replacements.
#[derive(Default, Clone)]
pub struct Session {
    http: Rc<RefCell<Http1Client>>,
}

pub fn open(source: &str, width: u32, height: u32) -> Result<View<'static>, String> {
    Session::default().open(source, width, height)
}

impl Session {
    pub fn open(&self, source: &str, width: u32, height: u32) -> Result<View<'static>, String> {
        let url = Url::new(source);
        let url = if url.scheme().is_empty() {
            let path = std::path::absolute(source).map_err(|e| e.to_string())?;
            Url::new(format!("file://{}", path.display()))
        } else {
            url
        };
        self.open_request(&Request::get(url), width, height)
    }

    pub fn open_request(
        &self,
        req: &Request,
        width: u32,
        height: u32,
    ) -> Result<View<'static>, String> {
        self.open_response(
            self.request(req)?,
            width,
            height,
            lodestone::PageFonts::default(),
        )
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

    /// The previous live view must be dropped before committing the response.
    pub fn open_response(
        &self,
        response: Response,
        width: u32,
        height: u32,
        fonts: lodestone::PageFonts,
    ) -> Result<View<'static>, String> {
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
        let document = Document::open_with_fonts(
            response.body,
            base.as_str(),
            Viewport::new(width, height),
            loader,
            fonts,
        )
        .map_err(|e| e.to_string())?;
        View::new(document).map_err(|e| e.to_string())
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
    fn load(&mut self, kind: Kind, url: &str) -> Option<Asset> {
        if let Some((_, _, hit)) = self
            .cache
            .iter()
            .find(|(k, key, _)| *k == kind && key == url)
        {
            return hit.as_ref().map(copy_asset);
        }
        if self.cache.len() >= 128 || url.len() > 4096 {
            return None;
        }
        let result = self.fetch(kind, url);
        let cost = result.as_ref().map_or(0, |asset| {
            asset.bytes.len() + asset.final_url.len() + asset.mime.as_ref().map_or(0, String::len)
        });
        let saved = if cost <= self.remaining {
            self.remaining -= cost;
            result.as_ref().map(copy_asset)
        } else {
            None
        };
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
    let target = current.resolve(href);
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
        let mut url = req
            .url
            .as_str()
            .split('?')
            .next()
            .unwrap_or_default()
            .to_owned();
        if !form.encoded.is_empty() {
            url.push('?');
            url.push_str(std::str::from_utf8(&form.encoded).map_err(|_| "invalid form encoding")?);
        }
        req.url = Url::new(url);
    }
    Ok(req)
}
