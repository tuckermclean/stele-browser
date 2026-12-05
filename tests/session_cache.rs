//! H06 session-cache tests. This file first holds the pins of the imported
//! criteria the node relies on (H01-AC-3, H01-AC-4, H05-AC-19).

use std::process::Command;

const HELLO_GOLDEN: &str = include_str!("../goldens/m0-hello.txt");

fn lib_rs() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs")).expect("read src/lib.rs")
}

fn run_stele(args: &[&str]) -> (String, bool) {
    let out = Command::new(env!("CARGO_BIN_EXE_stele"))
        .args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("run stele");
    (String::from_utf8_lossy(&out.stdout).into_owned(), out.status.success())
}

#[test]
fn h01_ac3_hello_line_is_exactly_the_golden_text() {
    assert_eq!(format!("{}\n", stele::HELLO_LINE), HELLO_GOLDEN, "H01-AC-3");
}

#[test]
fn h01_ac4_dom_util_stays_crate_private() {
    let lib = lib_rs();
    let decls: Vec<&str> = lib.lines().map(str::trim).filter(|l| l.contains("mod dom_util")).collect();
    assert_eq!(decls, vec!["mod dom_util;"], "H01-AC-4: dom_util must be a private `mod dom_util;`");
}

#[test]
fn h01_ac4_library_builds_with_dead_code_allowed() {
    let lib = lib_rs();
    assert!(
        lib.lines().any(|l| l.trim() == "#![allow(dead_code)]"),
        "H01-AC-4: src/lib.rs must keep `#![allow(dead_code)]`"
    );
}

#[test]
fn h05_ac19_no_argument_prints_hello_line() {
    let (stdout, ok) = run_stele(&[]);
    assert!(ok, "H05-AC-19: exit 0");
    assert_eq!(stdout, HELLO_GOLDEN, "H05-AC-19: no argument prints HELLO_LINE");
}

#[test]
fn h05_ac19_unrecognized_mode_prints_hello_line() {
    let (stdout, ok) = run_stele(&["--nonsense"]);
    assert!(ok, "H05-AC-19: exit 0");
    assert_eq!(stdout, HELLO_GOLDEN, "H05-AC-19: unrecognized mode prints HELLO_LINE");
}

// ---------------------------------------------------------------------------
// H06 session tests. They drive `stele::session`:
//   Session::load(&Url, width: u32) -> Result<(Session, RenderState), String>
//   Session::reflow(&self, width: u32) -> Result<RenderState, String>
//   RenderState { pub fragments: Vec<layout::Fragment>,
//                 pub bg_images: HashMap<String, Rc<RgbaImage>>, pub doc_height: u32 }
// ---------------------------------------------------------------------------

mod support;

use stele::fetch::Url;
use stele::layout::{Fragment, FragmentKind};
use stele::session::{RenderState, Session};
use support::counting::{CountingServer, Route};

const BG_TILE: &[u8] = include_bytes!("../fixtures/bg-tile.png");

const PAGE: &str = "<!DOCTYPE html><html><head><title>H06</title>\
<link rel=\"stylesheet\" href=\"/s.css\"></head>\
<body><div class=\"box\">hello</div></body></html>";

const SHEET: &str = "body { background-image: url(/bg.png); }\n\
.box { height: 40px; }\n\
@media (min-width: 600px) { .box { height: 120px; } }\n";

const NARROW: u32 = 400;
const WIDE: u32 = 800;

fn full_server() -> CountingServer {
    CountingServer::start(vec![
        ("/page.html", Route::ok("text/html", PAGE)),
        ("/s.css", Route::ok("text/css", SHEET)),
        ("/bg.png", Route::ok("image/png", BG_TILE)),
    ])
}

/// A fragment as the fields a test can reach (rect, kind, text, image size).
fn frag_sig(f: &Fragment) -> String {
    let r = &f.rect;
    let kind = match &f.kind {
        FragmentKind::Box { .. } => "box".to_string(),
        FragmentKind::Text { text, baseline, .. } => format!("text:{text:?}:{baseline}"),
        FragmentKind::Image { image } => format!("image:{}x{}", image.width, image.height),
    };
    format!(
        "{kind} @({},{}) {}x{} id={:?} fixed-clip={}",
        r.origin.x,
        r.origin.y,
        r.size.w,
        r.size.h,
        f.id,
        f.clip.is_some()
    )
}

fn sig(state: &RenderState) -> (Vec<String>, Vec<String>, u32) {
    let frags = state.fragments.iter().map(frag_sig).collect();
    let mut bgs: Vec<String> = state
        .bg_images
        .iter()
        .map(|(k, v)| format!("{k}:{}x{}:{}", v.width, v.height, v.pixels.len()))
        .collect();
    bgs.sort();
    (frags, bgs, state.doc_height)
}

fn box_heights(state: &RenderState) -> Vec<f32> {
    state
        .fragments
        .iter()
        .filter(|f| matches!(f.kind, FragmentKind::Box { .. }))
        .map(|f| f.rect.size.h)
        .collect()
}

#[test]
fn h06_ac1_load_requests_each_resource_once_and_resizes_request_nothing() {
    let server = full_server();
    let url = Url::new(server.url("/page.html"));
    let (session, state) = Session::load(&url, NARROW).expect("load");
    assert_eq!(server.count("/page.html"), 1, "H06-AC-1: one request for the document");
    assert_eq!(server.count("/s.css"), 1, "H06-AC-1: one request for the stylesheet");
    assert_eq!(server.count("/bg.png"), 1, "H06-AC-1: one request for the background image");
    assert_eq!(state.bg_images.len(), 1, "H06-AC-1: the load decoded the background image");
    let after_load = server.total();
    assert_eq!(after_load, 3, "H06-AC-1: nothing else was requested at load");
    for w in [WIDE, 320, 1024, 500, NARROW] {
        session.reflow(w).expect("reflow");
        assert_eq!(server.total(), after_load, "H06-AC-1: a resize to {w} made a request");
    }
    assert_eq!(server.count("/page.html"), 1, "H06-AC-1: document still requested once");
    assert_eq!(server.count("/s.css"), 1, "H06-AC-1: stylesheet still requested once");
    assert_eq!(server.count("/bg.png"), 1, "H06-AC-1: background image still requested once");
}

#[test]
fn h06_ac2_resize_equals_fresh_load_above_and_below_the_media_threshold() {
    let server = full_server();
    let url = Url::new(server.url("/page.html"));
    // Load narrow, resize wide; and load wide, resize narrow.
    let (narrow_session, narrow_load) = Session::load(&url, NARROW).expect("load narrow");
    let (wide_session, wide_load) = Session::load(&url, WIDE).expect("load wide");
    let resized_wide = narrow_session.reflow(WIDE).expect("reflow wide");
    let resized_narrow = wide_session.reflow(NARROW).expect("reflow narrow");
    assert_eq!(sig(&resized_wide), sig(&wide_load), "H06-AC-2: resize to {WIDE} equals a fresh load at {WIDE}");
    assert_eq!(
        sig(&resized_narrow),
        sig(&narrow_load),
        "H06-AC-2: resize to {NARROW} equals a fresh load at {NARROW}"
    );
    // The @media rule really changes the fragments between the two widths.
    let wh = box_heights(&wide_load);
    let nh = box_heights(&narrow_load);
    assert!(wh.contains(&120.0) && !wh.contains(&40.0), "H06-AC-2: rule applies at {WIDE}: {wh:?}");
    assert!(nh.contains(&40.0) && !nh.contains(&120.0), "H06-AC-2: rule absent at {NARROW}: {nh:?}");
    assert_ne!(sig(&wide_load).0, sig(&narrow_load).0, "H06-AC-2: the widths give different fragments");
    // A reflow chain ends the same as a fresh load too.
    let again = resized_wide.fragments.len();
    assert_eq!(again, wide_load.fragments.len(), "H06-AC-2: fragment counts agree");
}

#[test]
fn h06_ac3_failed_stylesheet_and_background_image_stay_absent_and_are_not_refetched() {
    // The page links /s.css (404 here); a second stylesheet carries the bg image
    // reference, and the image itself 404s.
    let page = "<!DOCTYPE html><html><head><link rel=\"stylesheet\" href=\"/missing.css\">\
<link rel=\"stylesheet\" href=\"/bgsheet.css\"></head><body><div class=\"box\">hello</div></body></html>";
    let sheet = "body { background-image: url(/missing.png); }\n.box { height: 40px; }\n";
    let server = CountingServer::start(vec![
        ("/page.html", Route::ok("text/html", page)),
        ("/bgsheet.css", Route::ok("text/css", sheet)),
    ]);
    let url = Url::new(server.url("/page.html"));
    let (session, state) = Session::load(&url, NARROW).expect("load");
    assert!(state.bg_images.is_empty(), "H06-AC-3: the failed background image is absent at load");
    let mut seen = vec![sig(&state)];
    for w in [WIDE, 320, 900, NARROW] {
        let s = session.reflow(w).expect("reflow");
        assert!(s.bg_images.is_empty(), "H06-AC-3: the failed background image stays absent at {w}");
        seen.push(sig(&s));
    }
    assert_eq!(server.count("/missing.css"), 1, "H06-AC-3: the failed stylesheet is requested once in total");
    assert_eq!(server.count("/missing.png"), 1, "H06-AC-3: the failed image is requested once in total");
    assert_eq!(server.count("/bgsheet.css"), 1, "H06-AC-3: the working stylesheet is requested once");
    assert_eq!(server.count("/page.html"), 1, "H06-AC-3: the document is requested once");
    // The failed stylesheet contributes nothing: the working sheet's rule applies.
    assert!(box_heights(&state).contains(&40.0), "H06-AC-3: the surviving sheet still applies");
    // The render equals one of a page that never referenced the failures.
    let clean_page = "<!DOCTYPE html><html><head><link rel=\"stylesheet\" href=\"/cleansheet.css\">\
</head><body><div class=\"box\">hello</div></body></html>";
    let clean = CountingServer::start(vec![
        ("/page.html", Route::ok("text/html", clean_page)),
        ("/cleansheet.css", Route::ok("text/css", ".box { height: 40px; }\n")),
    ]);
    let (_cs, clean_state) = Session::load(&Url::new(clean.url("/page.html")), NARROW).expect("load clean");
    assert_eq!(sig(&state), sig(&clean_state), "H06-AC-3: the render equals one without the failures");
}

/// The body of `fn <name>` in `src`: from its opening `{` to the matching `}`.
fn fn_body<'a>(src: &'a str, signature: &str) -> &'a str {
    let start = src.find(signature).unwrap_or_else(|| panic!("`{signature}` not found in src/main.rs"));
    block_from(&src[start..])
}

/// The `{ ... }` block that follows the first `{` of `s` (string/char-naive but
/// brace-balanced, which is enough for src/main.rs's code and comments here).
fn block_from(s: &str) -> &str {
    let open = s.find('{').expect("opening brace");
    let mut depth = 0usize;
    for (i, c) in s[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &s[open..open + i + 1];
                }
            }
            _ => {}
        }
    }
    panic!("unbalanced braces");
}

#[test]
fn h06_ac4_reflow_from_dom_and_the_resize_arm_do_not_collect_sheets_or_bg_images() {
    let main_rs = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/main.rs")).expect("read src/main.rs");
    let reflow = fn_body(&main_rs, "fn reflow_from_dom(");
    let run_x11 = fn_body(&main_rs, "fn run_x11(");
    let arm_at = run_x11.find("XIntent::Resize {").expect("XIntent::Resize arm in run_x11");
    let after_pattern = &run_x11[arm_at..];
    let arrow = after_pattern.find("=>").expect("`=>` of the Resize arm");
    let arm = block_from(&after_pattern[arrow..]);
    for (what, body) in [("reflow_from_dom", reflow), ("the XIntent::Resize arm of run_x11", arm)] {
        for name in ["collect_all_author_sheets", "collect_bg_images"] {
            assert!(!body.contains(name), "H06-AC-4: {what} must not name `{name}`");
        }
    }
}

fn image_count(state: &RenderState) -> usize {
    state.fragments.iter().filter(|f| matches!(f.kind, FragmentKind::Image { .. })).count()
}

#[test]
fn h06_ac1_img_is_fetched_once_and_resizes_request_nothing() {
    let page = "<!DOCTYPE html><html><head><title>H06</title></head>\
<body><img src=\"/pic.png\"><p>hello</p></body></html>";
    let server = CountingServer::start(vec![
        ("/page.html", Route::ok("text/html", page)),
        ("/pic.png", Route::ok("image/png", BG_TILE)),
    ]);
    let url = Url::new(server.url("/page.html"));
    let (session, state) = Session::load(&url, NARROW).expect("load");
    assert_eq!(server.count("/pic.png"), 1, "H06-AC-1: one request for the <img> at load");
    assert!(image_count(&state) >= 1, "H06-AC-1: the load carries the image fragment");
    let after_load = server.total();
    for w in [WIDE, 320, 1024, 500, NARROW] {
        let s = session.reflow(w).expect("reflow");
        assert_eq!(server.total(), after_load, "H06-AC-1: a resize to {w} of a page with an <img> made a request");
        assert_eq!(server.count("/pic.png"), 1, "H06-AC-1: the <img> is still requested once after a resize to {w}");
        assert!(image_count(&s) >= 1, "H06-AC-1: the reflow at {w} still carries the image fragment");
    }
}

#[test]
fn h06_ac1_frameset_load_fails_after_requesting_only_the_document() {
    let page = "<!DOCTYPE html><html><head><title>H06</title>\
<link rel=\"stylesheet\" href=\"/s.css\"></head>\
<frameset cols=\"50%,50%\"><frame src=\"/a.html\"><frame src=\"/b.html\"></frameset>\
<body><img src=\"/pic.png\"></body></html>";
    let server = CountingServer::start(vec![
        ("/page.html", Route::ok("text/html", page)),
        ("/s.css", Route::ok("text/css", SHEET)),
        ("/pic.png", Route::ok("image/png", BG_TILE)),
        ("/a.html", Route::ok("text/html", "<p>a</p>")),
        ("/b.html", Route::ok("text/html", "<p>b</p>")),
    ]);
    let url = Url::new(server.url("/page.html"));
    assert!(Session::load(&url, NARROW).is_err(), "H06-AC-1: a frameset load fails");
    assert_eq!(server.count("/page.html"), 1, "H06-AC-1: the document was requested once");
    for p in ["/s.css", "/pic.png", "/a.html", "/b.html"] {
        assert_eq!(server.count(p), 0, "H06-AC-1: a frameset load requested {p}");
    }
    assert_eq!(server.total(), 1, "H06-AC-1: a frameset load requested only the document");
}

// ---------------------------------------------------------------------------
// R07 pins: B01-AC-8 (release profile) and the parts of H05-AC-20 the node's
// change can break (`--x11` connect failure, auto-detect fallback line).

#[test]
fn r07_b01_ac8_release_profile_is_size_first_and_aborts() {
    let toml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).expect("read Cargo.toml");
    let mut in_table = false;
    let mut got: Vec<(String, String)> = Vec::new();
    for line in toml.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_table = l == "[profile.release]";
            continue;
        }
        if in_table && !l.is_empty() && !l.starts_with('#') {
            if let Some((k, v)) = l.split_once('=') {
                got.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
    }
    let want = [
        ("opt-level", "\"z\""),
        ("lto", "\"fat\""),
        ("codegen-units", "1"),
        ("panic", "\"abort\""),
        ("strip", "true"),
    ];
    for (k, v) in want {
        let found: Vec<&str> = got.iter().filter(|(gk, _)| gk == k).map(|(_, gv)| gv.as_str()).collect();
        assert_eq!(found, vec![v], "B01-AC-8: [profile.release] {k} must be {v}");
    }
    assert_eq!(got.len(), want.len(), "B01-AC-8: [profile.release] holds exactly these keys: {got:?}");
}

/// Runs stele with a controlled environment and an unreachable display;
/// returns (exit code, stderr). Killed after a timeout so it cannot hang.
fn r07_run_unreachable_display(args: &[&str]) -> (Option<i32>, String) {
    use std::io::Read;
    use std::process::Stdio;
    let scratch = std::env::temp_dir().join(format!("R07-x11-{}-{}", std::process::id(), args.len()));
    std::fs::create_dir_all(&scratch).expect("scratch");
    let page = scratch.join("page.html");
    std::fs::write(&page, "<!DOCTYPE html><html><body><p>R07</p></body></html>").expect("page");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_stele"));
    cmd.args(args)
        .arg(&page)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", &scratch)
        .env("DISPLAY", ":977")
        .env("XAUTHORITY", scratch.join("no-such-xauthority"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("spawn stele");
    let mut err = child.stderr.take().expect("stderr");
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let mut buf = Vec::new();
        let _ = err.read_to_end(&mut buf);
        s.push_str(&String::from_utf8_lossy(&buf));
        s
    });
    let start = std::time::Instant::now();
    let code = loop {
        if let Some(st) = child.try_wait().expect("wait") {
            break st.code();
        }
        if start.elapsed() > std::time::Duration::from_secs(20) {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let stderr = reader.join().expect("reader");
    let _ = std::fs::remove_dir_all(&scratch);
    (code, stderr)
}

#[test]
fn r07_h05_ac20_explicit_x11_without_a_server_exits_1() {
    let (code, stderr) = r07_run_unreachable_display(&["--x11"]);
    assert_eq!(code, Some(1), "H05-AC-20: explicit --x11 with no X server exits 1; stderr: {stderr}");
    assert!(
        stderr.lines().any(|l| l.starts_with("stele: --x11: could not connect to the X server")),
        "H05-AC-20: stderr names the --x11 connect failure; stderr: {stderr}"
    );
}

#[test]
fn r07_h05_ac20_auto_detect_falls_back_to_the_terminal_shell_with_a_notice() {
    let (_code, stderr) = r07_run_unreachable_display(&[]);
    assert!(
        stderr.lines().any(|l| l == "stele: no reachable X server; falling back to the terminal shell"),
        "H05-AC-20: unreachable DISPLAY prints the fallback line; stderr: {stderr}"
    );
    assert!(
        !stderr.contains("--x11: could not connect"),
        "H05-AC-20: the auto-detect path is not the explicit --x11 error; stderr: {stderr}"
    );
}

// ---- R07 pins: the parts of R06-AC-15 that R07 keeps in `backend::x11` ----

fn r07_r06_ac15_fragment(interactive: stele::layout::Interactive) -> Fragment {
    use stele::layout::{Point, Rect, Size};
    Fragment {
        rect: Rect { origin: Point { x: 0.0, y: 0.0 }, size: Size { w: 10.0, h: 10.0 } },
        kind: FragmentKind::Box { style: stele::style::ComputedStyle::default() },
        interactive: Some(interactive),
        clip: None,
        id: None,
        is_fixed: false,
    }
}

/// R06-AC-15 (kept part): a `nohref` area under the point does not overwrite
/// an earlier match.
#[test]
fn r07_r06_ac15_nohref_area_does_not_overwrite_an_earlier_link_match() {
    use stele::backend::x11::hit_test_pixel;
    use stele::layout::{image_map::parse_area, Interactive, Size};
    let nohref = parse_area(Some("rect"), Some("0,0,10,10"), None).expect("nohref area");
    assert!(nohref.href.is_none());
    let fragments = vec![
        r07_r06_ac15_fragment(Interactive::Link { href: "/earlier".into() }),
        r07_r06_ac15_fragment(Interactive::ImageMap {
            areas: vec![nohref].into(),
            natural: Size { w: 10.0, h: 10.0 },
        }),
    ];
    assert_eq!(hit_test_pixel(&fragments, 5.0, 5.0), Some("/earlier".to_string()));
}

/// R06-AC-15 (kept part): clicks keep their order between scroll runs.
#[test]
fn r07_r06_ac15_coalesce_keeps_click_order_between_scroll_runs() {
    use stele::backend::x11::{coalesce, XIntent};
    let batch = vec![
        XIntent::ScrollBy(60),
        XIntent::Click { x: 1, y: 2 },
        XIntent::ScrollBy(60),
        XIntent::ScrollBy(60),
        XIntent::Click { x: 3, y: 4 },
        XIntent::Click { x: 5, y: 6 },
        XIntent::ScrollBy(-10),
    ];
    assert_eq!(
        coalesce(batch),
        vec![
            XIntent::ScrollBy(60),
            XIntent::Click { x: 1, y: 2 },
            XIntent::ScrollBy(120),
            XIntent::Click { x: 3, y: 4 },
            XIntent::Click { x: 5, y: 6 },
            XIntent::ScrollBy(-10),
        ]
    );
}

/// R06-AC-15 (kept part): Quit passes through in order; it breaks a scroll run
/// and does not drop what follows it.
#[test]
fn r07_r06_ac15_coalesce_keeps_quit_in_order_and_breaks_scroll_runs() {
    use stele::backend::x11::{coalesce, XIntent};
    let batch = vec![
        XIntent::ScrollBy(60),
        XIntent::ScrollBy(60),
        XIntent::Click { x: 1, y: 2 },
        XIntent::Quit,
        XIntent::ScrollBy(5),
        XIntent::ScrollBy(5),
    ];
    assert_eq!(
        coalesce(batch),
        vec![
            XIntent::ScrollBy(120),
            XIntent::Click { x: 1, y: 2 },
            XIntent::Quit,
            XIntent::ScrollBy(10),
        ]
    );
}
