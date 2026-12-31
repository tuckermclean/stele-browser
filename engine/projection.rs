//! Read-only projection of the current engine layout for non-pixel hosts.
//! The engine has exactly one live, thread-bound document. All callback data
//! is copied while that document is borrowed, before any host code can run.
use crate::View;
use std::ffi::{c_char, c_void, CStr};

pub struct TextRun {
    pub x: i32,
    pub y: i32,
    pub text: String,
    pub foreground: u32,
    pub background: Option<u32>,
    pub href: Option<String>,
}

type Emit =
    unsafe extern "C" fn(*mut c_void, *const c_char, usize, i32, i32, u32, i32, *const c_char);
type Rect = unsafe extern "C" fn(*mut c_void, usize, i32, i32, u32, u32);

thread_local! {
    static DARK: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

pub fn color_scheme() -> Option<bool> {
    DARK.get()
}

pub fn set_color_scheme(dark: Option<bool>) {
    DARK.set(dark);
}

// Called after acquiring the engine lease, before the first cascade.
pub(crate) unsafe fn apply_preferences(backgrounds: bool) {
    unsafe { stele_preferences(backgrounds.into(), DARK.get().map_or(-1, i32::from)) };
}

unsafe extern "C" {
    fn stele_preferences(backgrounds: i32, dark: i32);
    fn stele_text_runs(visit: Emit, context: *mut c_void, terminal: i32, rule: Option<Rect>);
    fn stele_capture_origin(y: i32);
    fn stele_content_height() -> u32;
    fn stele_controls(visit: Rect, context: *mut c_void);
}

/// Keep fixed elements attached to the first scroll position during a
/// multi-band capture. Opening the next document resets this preference.
pub fn capture_origin(_view: &mut View<'_>, y: i32) {
    // SAFETY: the exclusive borrow owns the current document.
    unsafe { stele_capture_origin(y) }
}

/// Bottom of the laid-out boxes, excluding any blank viewport tail.
pub fn content_height(_view: &View<'_>) -> u32 {
    // SAFETY: the borrow owns the active document until this call returns.
    unsafe { stele_content_height() }
}

pub fn text_runs(view: &View<'_>) -> Result<Vec<TextRun>, String> {
    collect(view, false).map(|(text, _)| text)
}

/// Project outside markers into the text stream for the character grid.
pub type GridProjection = (Vec<TextRun>, Vec<ControlBox>);
pub fn terminal_runs(view: &View<'_>) -> Result<GridProjection, String> {
    collect(view, true)
}

fn collect(_view: &View<'_>, terminal: bool) -> Result<GridProjection, String> {
    unsafe extern "C" fn visit(
        ctx: *mut c_void,
        data: *const c_char,
        len: usize,
        x: i32,
        y: i32,
        foreground: u32,
        bg: i32,
        href: *const c_char,
    ) {
        // SAFETY: the walker passes a counted, non-null byte range from the
        // text box and an optional NUL-terminated attribute from the DOM.
        let bytes = unsafe { std::slice::from_raw_parts(data.cast(), len) };
        let href = if href.is_null() {
            None
        } else {
            Some(
                unsafe { CStr::from_ptr(href) }
                    .to_string_lossy()
                    .into_owned(),
            )
        };
        let output = unsafe { &mut *ctx.cast::<GridProjection>() };
        output.0.push(TextRun {
            x,
            y,
            text: String::from_utf8_lossy(bytes).into_owned(),
            foreground,
            background: u32::try_from(bg).ok(),
            href,
        });
    }
    unsafe extern "C" fn rule(ctx: *mut c_void, edges: usize, x: i32, y: i32, w: u32, h: u32) {
        // SAFETY: this shares the text callback's owned output and lifetime.
        unsafe { &mut *ctx.cast::<GridProjection>() }
            .1
            .push((edges, x, y, w, h));
    }
    let mut output = GridProjection::default();
    // SAFETY: the view holds the exclusive lease to the document. The C
    // walker synchronously calls visit and never keeps the context.
    unsafe {
        stele_text_runs(
            visit,
            (&mut output as *mut GridProjection).cast(),
            terminal.into(),
            terminal.then_some(rule),
        )
    };
    Ok(output)
}

pub type ControlBox = (usize, i32, i32, u32, u32);
pub fn control_boxes(_view: &View<'_>) -> Vec<ControlBox> {
    unsafe extern "C" fn visit(ctx: *mut c_void, index: usize, x: i32, y: i32, w: u32, h: u32) {
        unsafe { &mut *ctx.cast::<Vec<ControlBox>>() }.push((index, x, y, w, h));
    }
    let mut output = Vec::<ControlBox>::new();
    // SAFETY: same synchronous lease and owned-output contract as text_runs.
    unsafe { stele_controls(visit, (&mut output as *mut Vec<ControlBox>).cast()) };
    output
}
