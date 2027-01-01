//! Stele owns the connection, chrome, navigation and URL policy. A single
//! worker owns every Lodestone object, including destruction during navigation.
//! Only owned requests, events and completed frames cross the thread boundary.

use super::{
    classify_x11_intent, normalize_address_input, resolve_url, x11_chrome_state, x11_edit_arg,
    DEFAULT_X11_HEIGHT, DEFAULT_X11_WIDTH,
};
use lodestone::{Action, Paint, View};
use protolith::{
    canvas::Canvas,
    x11::{Connection, Event, Key, MouseButton, Waker, WindowId},
};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    mpsc::{self, Receiver, Sender, SyncSender},
    Arc,
};
use std::time::Instant;
use stele::{
    backend::{
        address_edit::AddressEdit,
        chrome::{self, ChromeLayout},
        x11::{EditIntent, XIntent},
    },
    browser::History,
    fetch::{Request, Url},
    lodestone_host::{follow, submit, Session},
    surface::{Color, MemSurface, Rect},
};

type Size = (u32, u32);
type Position = (i32, i32);
type Page = View<'static>;

enum Command {
    Open(Request, Size, Position, lodestone::PageFonts, usize),
    Resize(Size, usize),
    Input(Event),
}

// A tentative navigation only becomes a history entry once we display its first
// frame. A superseding request can therefore cancel it without a phantom entry.
enum Visit {
    Initial,
    Push,
    Back,
    Forward,
    Reload,
}

enum Update {
    Frame(Canvas, Position, bool, Url, usize),
    Quit,
    Navigate(Request),
    // Tag resize and paint failures like frames. Navigation errors must
    // still resolve the pending visit even if a resize followed Open.
    Status(String, bool, Option<usize>),
}

struct Worker {
    inbox: Receiver<(usize, Command)>,
    outbox: SyncSender<(usize, Update)>,
    latest: Arc<AtomicUsize>,
    wake: Waker,
}

impl Worker {
    fn run(self) {
        let session = Session::default();
        let mut page: Option<Page> = None;
        let mut images = false;
        let mut id = 0;
        let mut page_id = 0;
        let mut resize_seq = 0;
        let mut effective = Url::new("");
        loop {
            let command = if images {
                match self.inbox.try_recv() {
                    Ok(cmd) => Some(cmd),
                    Err(mpsc::TryRecvError::Disconnected) => break,
                    Err(mpsc::TryRecvError::Empty) => None,
                }
            } else {
                match self.inbox.recv() {
                    Ok(cmd) => Some(cmd),
                    Err(_) => break,
                }
            };
            if let Some((tag, _)) = &command {
                id = *tag;
            }
            if id != self.latest.load(Ordering::Acquire) {
                images = false;
                continue;
            }
            let mut failure_seq = None;
            let result = match command {
                Some((_, Command::Open(req, (w, h), (x, y), fonts, displayed))) => {
                    resize_seq = 0;
                    images = false;
                    // A superseded, never-displayed document cannot safely
                    // handle events for the canvas still visible in chrome.
                    if displayed != page_id {
                        page.take();
                    }
                    session.request(&req).and_then(|response| {
                        if id != self.latest.load(Ordering::Acquire) {
                            return Ok(None);
                        }
                        // Keep the old document through transport errors.
                        // The engine lease must be released before parsing.
                        Session::check_document(&response)?;
                        page.take();
                        page_id = id;
                        effective = response.final_url.clone();
                        let mut next = session.open_response(response, w, h, fonts)?;
                        next.document_mut().sample_memory();
                        next.document_mut().scroll_to(x, y);
                        if let Some((_, fragment)) = req.url.as_str().split_once('#') {
                            next.document_mut().fragment(fragment);
                        }
                        page = Some(next);
                        images = true;
                        Ok(None)
                    })
                }
                Some((_, Command::Resize((w, h), seq))) => {
                    let Some(view) = &mut page else { continue };
                    resize_seq = seq;
                    failure_seq = Some(seq);
                    images = true;
                    view.resize(w, h).map(|_| None).map_err(|e| e.to_string())
                }
                Some((_, Command::Input(event))) => {
                    let Some(view) = &mut page else { continue };
                    match view.handle(&event) {
                        Ok(Action::Idle)
                            if !view.control_focused()
                                && matches!(
                                    classify_x11_intent(&event, view.canvas().height(), false),
                                    Some(XIntent::Quit)
                                ) =>
                        {
                            if self.outbox.send((id, Update::Quit)).is_err()
                                || self.wake.wake().is_err()
                            {
                                break;
                            }
                            continue;
                        }
                        Ok(Action::Idle) => continue,
                        Ok(Action::Redraw) => {
                            // Scroll and zoom can expose previously invisible images.
                            images = true;
                            Ok(None)
                        }
                        Ok(Action::Follow(href)) => follow(view.document().base(), &href).map(Some),
                        Ok(Action::Submit(form)) => submit(view.document().base(), form).map(Some),
                        Ok(Action::InvalidForm) => Err("Check form fields".into()),
                        Ok(Action::UnsupportedEncoding) => Err("Unsupported form encoding".into()),
                        Err(e) => Err(e.to_string()),
                    }
                }
                None => {
                    let Some(view) = &mut page else { continue };
                    view.document_mut()
                        .load_next_image()
                        .and_then(|more| {
                            images = more;
                            if more {
                                view.resize(view.canvas().width(), view.canvas().height())?;
                            }
                            Ok(None)
                        })
                        .map_err(|e| e.to_string())
                }
            };
            let update = match result {
                Err(e) => {
                    images = false;
                    // A failed resize leaves no input-safe frame. End reflow
                    // like a failed paint, without replaying the resize.
                    let live = failure_seq.is_none() && page.is_some();
                    Update::Status(e, live, failure_seq)
                }
                Ok(Some(req)) => Update::Navigate(req),
                Ok(None) => {
                    let Some(view) = &mut page else { continue };
                    if id != self.latest.load(Ordering::Acquire) {
                        continue;
                    }
                    match view
                        .document_mut()
                        .paint_while(|| id == self.latest.load(Ordering::Acquire))
                    {
                        Ok(Paint::Interrupted) => continue,
                        Ok(Paint::Complete) => {
                            let offset = view.document().offset();
                            Update::Frame(
                                view.compose().clone(),
                                offset,
                                images,
                                effective.clone(),
                                resize_seq,
                            )
                        }
                        Err(e) => {
                            images = false;
                            Update::Status(e.to_string(), false, Some(resize_seq))
                        }
                    }
                }
            };
            if self.outbox.send((id, update)).is_err() || self.wake.wake().is_err() {
                break;
            }
        }
    }
}

/// Only a host-supplied name may reach X11. No server connection or page
/// pointer is sent to the worker, only the local snapshot needed at layout.
fn page_fonts(conn: &mut Connection, stats: bool) -> lodestone::PageFonts {
    let mut fonts = lodestone::PageFonts::default();
    if let Ok(name) = std::env::var("STELE_X11_PAGE_FONT") {
        use lodestone::fonts::{Family, Request, Server};
        let mut server = Server::new(conn.client(), 256 * 1024);
        let metrics = fonts.bind_x11(
            &mut server,
            &name,
            Request {
                family: Family::Sans,
                size_64: 16 * 64,
                bold: false,
                italic: false,
            },
        );
        if stats {
            eprintln!(
                "Page font 16px sans: {:?}, {} retained bytes",
                metrics.source,
                fonts.storage_bytes()
            );
        }
    }
    fonts
}

struct Shell {
    conn: Connection,
    history: History,
    pending: Option<Visit>,
    back: Vec<Position>,
    forward: Vec<Position>,
    offset: Position,
    started: Instant,
    first_us: Option<u128>,
    stats: bool,
    edit: AddressEdit,
    width: u32,
    height: u32,
    status: String,
    loading: bool,
    frame: Option<Canvas>,
    reflowing: bool,
    resize_seq: usize,
    displayed: usize,
    latest: Arc<AtomicUsize>,
    tx: Sender<(usize, Command)>,
}

impl Shell {
    fn send(&self, command: Command) -> Result<(), String> {
        // A retained preview is no longer a valid target for page input.
        if matches!(command, Command::Input(_))
            && (self.frame.is_none() || self.pending.is_some() || self.reflowing)
        {
            return Ok(());
        }
        self.tx
            .send((self.latest.load(Ordering::Acquire), command))
            .map_err(|_| "document worker stopped".to_string())
    }

    fn open(&mut self, request: Request, visit: Visit) -> Result<(), String> {
        let offset = match visit {
            Visit::Initial | Visit::Push => (0, 0),
            Visit::Back => self.back.last().copied().unwrap_or_default(),
            Visit::Forward => self.forward.last().copied().unwrap_or_default(),
            Visit::Reload => self.offset,
        };
        self.pending = Some(visit);
        self.edit.blur();
        self.loading = true;
        self.status = "Loading...".into();
        self.started = Instant::now();
        self.first_us = None;
        self.latest.fetch_add(1, Ordering::AcqRel);
        self.resize_seq = 0;
        let fonts = page_fonts(&mut self.conn, self.stats);
        self.send(Command::Open(request, self.size(), offset, fonts, self.displayed))
    }

    fn size(&self) -> Size {
        let viewport = chrome::layout(self.width, self.height).viewport;
        (viewport.w.max(1), viewport.h.max(1))
    }

    fn navigate(&mut self, request: Request) -> Result<(), String> {
        self.open(request, Visit::Push)
    }

    fn commit(&mut self, url: Url) {
        match self.pending.take() {
            Some(Visit::Initial) => self.history = History::new(url),
            Some(Visit::Push) => {
                self.back.push(self.offset);
                self.forward.clear();
                self.history.navigate(url);
            }
            Some(Visit::Back) => {
                self.forward.push(self.offset);
                self.back.pop();
                self.history.back();
                self.history.replace_current(url);
            }
            Some(Visit::Forward) => {
                self.back.push(self.offset);
                self.forward.pop();
                self.history.forward();
                self.history.replace_current(url);
            }
            Some(Visit::Reload) => self.history.replace_current(url),
            None => {}
        }
    }

    fn edit_address(&mut self, op: EditIntent) -> Result<(), String> {
        match op {
            EditIntent::Insert(c) => self.edit.insert_char(c),
            EditIntent::Backspace => self.edit.backspace(),
            EditIntent::Delete => self.edit.delete_forward(),
            EditIntent::Left => self.edit.move_left(),
            EditIntent::Right => self.edit.move_right(),
            EditIntent::Home => self.edit.move_home(),
            EditIntent::End => self.edit.move_end(),
            EditIntent::Cancel => self.edit.blur(),
            EditIntent::Commit => {
                if let Some(raw) = self.edit.commit() {
                    return self
                        .navigate(Request::get(resolve_url(&normalize_address_input(&raw))));
                }
            }
        }
        Ok(())
    }

    fn toolbar(&mut self, layout: &ChromeLayout, x: i32, y: i32) -> Result<(), String> {
        let hit = |r: Rect| x >= r.x && y >= r.y && x < r.x + r.w as i32 && y < r.y + r.h as i32;
        if hit(layout.address) {
            if !self.edit.focused {
                self.edit.focus(self.history.current().as_str());
            }
            return Ok(());
        }
        self.edit.blur();
        if hit(layout.attest) {
            return self.navigate(Request::get(Url::new("about:attestations")));
        }
        let mut target = self.history.clone();
        let visit = if hit(layout.back) && target.back() {
            Visit::Back
        } else if hit(layout.forward) && target.forward() {
            Visit::Forward
        } else if hit(layout.reload) {
            Visit::Reload
        } else {
            return Ok(());
        };
        self.open(Request::get(target.current().clone()), visit)
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(frame) = self.frame.take() {
            let old = chrome::layout(self.width, self.height).viewport;
            let new = chrome::layout(width, height).viewport;
            let rows = old.h.min(new.h) as usize;
            let (src, dst) = (old.w as usize, new.w as usize);
            let cols = src.min(dst);
            let mut pixels = frame.into_pixels();
            let len = dst * height as usize;
            // Grow without doubling the allocation. Keep the old tail until
            // all source rows have been read, even when shrinking in height.
            if len > pixels.len() {
                pixels.reserve_exact(len - pixels.len());
                pixels.resize(len, 0xffffff);
            }
            // Both viewports start below the same toolbar when rows overlap.
            // Widen bottom-up and narrow top-down to avoid clobbering unread rows.
            for i in 0..rows {
                let row = if dst > src { rows - 1 - i } else { i };
                let from = (old.y as usize + row) * src;
                let to = (new.y as usize + row) * dst;
                pixels.copy_within(from..from + cols, to);
                pixels[to + cols..to + dst].fill(0xffffff);
            }
            // The old status bar may now be inside the page.
            pixels[(new.y as usize + rows) * dst..(new.y as usize + new.h as usize) * dst]
                .fill(0xffffff);
            pixels.truncate(len);
            pixels.shrink_to_fit();
            self.frame = Some(Canvas::from_pixels(pixels, width, height)?);
            self.reflowing = true;
        }
        self.width = width;
        self.height = height;
        self.queue_resize()?;
        Ok(())
    }

    // Within a navigation, dimensions alone cannot distinguish A → B → A.
    fn queue_resize(&mut self) -> Result<(), String> {
        self.resize_seq += 1;
        self.send(Command::Resize(self.size(), self.resize_seq))
    }

    // The shell only needs the composed window. Keep its storage across
    // paints and drop the incoming page as soon as its opaque rows land.
    fn install_page(&mut self, page: Canvas) {
        self.reflowing = false;
        let area = chrome::layout(self.width, self.height).viewport;
        let frame = self.frame.get_or_insert_with(|| Canvas::new(self.width, self.height));
        let start = area.y as usize * self.width as usize;
        let len = area.h as usize * self.width as usize;
        // The receiver checks the current viewport dimensions before commit.
        frame.pixels_mut()[start..start + len].copy_from_slice(&page.pixels()[..len]);
    }

    fn present(&mut self, window: WindowId, page_changed: bool) -> Result<(), Box<dyn std::error::Error>> {
        // Draw both strips together. Keep the page in native XRGB throughout.
        let layout = chrome::layout(self.width, self.height);
        let bars = chrome::layout(self.width, layout.top.h + layout.status.h);
        let state = x11_chrome_state(
            &self.history,
            &self.status,
            self.loading,
            0,
            x11_edit_arg(&self.edit),
        );
        let mut strip = MemSurface::new(self.width, bars.top.h + bars.status.h, Color::WHITE);
        chrome::draw(&mut strip, &bars, &state);
        // Present white paper only when there is no committed document.
        let blank_view = self.frame.is_none();
        let mut blank;
        let frame = match &mut self.frame {
            Some(canvas) => canvas,
            None => {
                blank = Canvas::new(self.width, self.height);
                blank.fill(0xffffff);
                &mut blank
            }
        };
        let bars_frame =
            protolith::Frame::rgba8(strip.bytes(), self.width, bars.top.h + bars.status.h)?;
        for (src, dest) in [(bars.top, layout.top), (bars.status, layout.status)] {
            frame.blit(
                &bars_frame,
                protolith::Rect::new(src.x, src.y, src.w, src.h),
                dest.x,
                dest.y,
            );
        }
        if page_changed || blank_view {
            self.conn.present(window, &frame.frame())?;
        } else {
            for bar in [layout.top, layout.status] {
                if bar.h != 0 {
                    let area = protolith::Rect::new(bar.x, bar.y, bar.w, bar.h);
                    self.conn.present_rect(window, &frame.frame(), area)?;
                }
            }
        }
        Ok(())
    }
}

pub(super) fn run(
    mut conn: Connection,
    window: WindowId,
    history: History,
    resize: impl Fn(&Event) -> Option<Size>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (tx, inbox) = mpsc::channel();
    // Back pressure bounds the queue to one completed content frame.
    let (outbox, rx) = mpsc::sync_channel(1);
    let latest = Arc::new(AtomicUsize::new(0));
    let worker = Worker {
        inbox,
        outbox,
        latest: latest.clone(),
        wake: conn.waker()?,
    };
    let scheme = lodestone::projection::color_scheme();
    std::thread::Builder::new()
        .name("document".into())
        .spawn(move || {
            lodestone::projection::set_color_scheme(scheme);
            worker.run()
        })?;
    let mut shell = Shell {
        conn,
        history,
        pending: None,
        back: Vec::new(),
        forward: Vec::new(),
        offset: (0, 0),
        started: Instant::now(),
        first_us: None,
        stats: std::env::var_os("STELE_X11_STATS").is_some(),
        edit: AddressEdit::default(),
        width: DEFAULT_X11_WIDTH,
        height: DEFAULT_X11_HEIGHT,
        status: String::new(),
        loading: true,
        frame: None,
        reflowing: false,
        resize_seq: 0,
        displayed: 0,
        latest,
        tx,
    };
    shell.open(
        Request::get(shell.history.current().clone()),
        Visit::Initial,
    )?;
    shell.present(window, true)?;
    loop {
        let mut event = shell.conn.wait_event()?;
        let layout = chrome::layout(shell.width, shell.height);
        let mut frame = false;
        let resized = matches!(event, Event::Resized { .. });
        let click = matches!(
            event,
            Event::Button {
                button: MouseButton::Left,
                pressed: true,
                ..
            }
        );
        match &mut event {
            Event::CloseRequested { .. } | Event::Destroyed { .. } => break,
            Event::Wake => {
                let Ok((tag, update)) = rx.try_recv() else {
                    continue;
                };
                if tag != shell.latest.load(Ordering::Acquire) {
                    continue;
                }
                match update {
                    Update::Quit => break,
                    Update::Frame(canvas, offset, more, url, seq) => {
                        if seq != shell.resize_seq
                            || (canvas.width(), canvas.height()) != shell.size()
                        {
                            continue;
                        }
                        if shell.pending.is_some() {
                            shell.displayed = tag;
                        }
                        shell.commit(url);
                        frame = true;
                        shell.offset = offset;
                        shell.install_page(canvas);
                        shell.loading = more;
                        shell.status = if more { "Loading images..." } else { "Done" }.into();
                    }
                    Update::Navigate(req) => shell.navigate(req)?,
                    Update::Status(message, live, failure_seq) => {
                        if failure_seq.is_some_and(|seq| seq != shell.resize_seq) {
                            continue;
                        }
                        if !live {
                            shell.frame = None;
                            shell.displayed = 0;
                            shell.reflowing = false;
                        } else if shell.pending.is_some()
                            && shell.reflowing
                            && shell.resize_seq == 0
                        {
                            // Open superseded the retained page's resize. Replay it
                            // once unless a newer resize already follows this Open.
                            shell.queue_resize()?;
                        }
                        shell.pending = None;
                        shell.loading = false;
                        shell.status = message;
                    }
                }
            }
            Event::Resized { .. } => {
                let Some((width, height)) = resize(&event) else {
                    continue;
                };
                shell.resize(width, height)?;
            }
            Event::Key {
                key,
                modifiers,
                pressed: true,
                ..
            } => {
                if modifiers.ctrl && matches!(key, Key::Character('q' | 'Q')) {
                    break;
                }
                if shell.edit.focused {
                    if let Some(XIntent::Edit(op)) = classify_x11_intent(&event, shell.height, true)
                    {
                        shell.edit_address(op)?;
                    }
                } else if *key == Key::F(5) {
                    shell.open(Request::get(shell.history.current().clone()), Visit::Reload)?;
                } else if *key == Key::Escape {
                    break;
                } else {
                    shell.send(Command::Input(event))?;
                    continue;
                }
            }
            Event::Button { x, y, .. }
            | Event::Motion { x, y, .. }
            | Event::Scroll { x, y, .. } => {
                if *y < layout.viewport.y || *y >= layout.status.y {
                    if click {
                        shell.toolbar(&layout, *x, *y)?;
                    } else {
                        continue;
                    }
                } else {
                    *y -= layout.viewport.y;
                    if click {
                        shell.edit.blur();
                    }
                    shell.send(Command::Input(event))?;
                    continue;
                }
            }
            Event::PointerLeft { .. } => {
                shell.send(Command::Input(event))?;
                continue;
            }
            _ => continue,
        }
        shell.present(window, frame || resized)?;
        if shell.stats && frame {
            let elapsed = shell.started.elapsed().as_micros();
            let preview = *shell.first_us.get_or_insert(elapsed);
            eprintln!("lodestone page={} preview_us={preview} present_us={elapsed} images_done={} scroll_x={} scroll_y={}",
                shell.latest.load(Ordering::Acquire), !shell.loading, shell.offset.0, shell.offset.1);
        }
    }
    Ok(())
}
