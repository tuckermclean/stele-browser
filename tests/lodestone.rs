//! R11 exercises the real Stele executable with the single default Lodestone host.
use std::fs;
use std::process::Command;

#[test]
fn default_viewport_uses_lodestone_and_reports_paint_on_stderr() {
    let dir = std::env::temp_dir().join(format!("stele-r11-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("page.html");
    let output = dir.join("page.png");
    fs::write(&source, "<!doctype html><style>body{margin:0}main{background:#123456;width:120px;height:96px}</style><main></main>").unwrap();
    let render = || {
        Command::new(env!("CARGO_BIN_EXE_stele"))
            .env_remove("STELE_LODESTONE")
            .args([
                "--headless",
                "--stats",
                "--dump-png",
                "--viewport-height",
                "240",
            ])
            .arg(&source)
            .arg(&output)
            .output()
            .unwrap()
    };
    let result = render();
    let report = String::from_utf8_lossy(&result.stderr);
    assert!(result.stdout.is_empty());
    assert!(result.status.success(), "{report}");
    let line = report
        .lines()
        .find(|s| s.starts_with("lodestone page=1 "))
        .expect("missing per-page Lodestone counters");
    let micros = |name: &str| {
        line.split_whitespace()
            .find_map(|field| field.strip_prefix(name))
            .unwrap()
            .parse::<u64>()
            .unwrap()
    };
    assert!(micros("preview_us=") <= micros("paint_us="));
    let mut decoder = png::Decoder::new(fs::File::open(&output).unwrap())
        .read_info()
        .unwrap();
    let mut bytes = vec![0; decoder.output_buffer_size()];
    let info = decoder.next_frame(&mut bytes).unwrap();
    assert_eq!((info.width, info.height), (800, 240));
    assert_eq!(info.color_type, png::ColorType::Rgba);
    let pixel = |x: usize, y: usize| &bytes[(y * 800 + x) * 4..][..4];
    assert_eq!(pixel(50, 50), &[0x12, 0x34, 0x56, 255]);
    assert_ne!(pixel(150, 50), pixel(50, 50));
    fs::remove_file(&output).unwrap();
    fs::remove_file(&source).unwrap();
    assert!(!render().status.success(), "missing document must fail");
    assert!(!output.exists());
    fs::remove_dir(dir).unwrap();
}

mod host {
    use lodestone::Submission;
    use stele::fetch::Method;
    use stele::lodestone_host::{follow, open, submit};

    #[test]
    fn links_and_forms_are_stele_requests() {
        let base = "https://example.org/dir/index.html";
        assert_eq!(
            follow(base, "next").unwrap().url.as_str(),
            "https://example.org/dir/next"
        );
        assert!(follow(base, "file:///etc/passwd").is_err());
        assert!(follow(base, "javascript:alert(0)").is_err());
        let form = |post| Submission {
            post,
            action: "find?old=1".into(),
            encoded: b"q=word+pair".to_vec(),
        };
        let get = submit(base, form(false)).unwrap();
        assert_eq!(get.method, Method::Get);
        assert_eq!(get.url.as_str(), "https://example.org/dir/find?q=word+pair");
        assert!(get.body.is_empty());
        let post = submit(base, form(true)).unwrap();
        assert_eq!(post.method, Method::Post);
        assert_eq!(post.url.as_str(), "https://example.org/dir/find?old=1");
        assert_eq!(post.body, b"q=word+pair");
        assert!(post
            .headers
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("content-type")
                && v == "application/x-www-form-urlencoded"));
        assert!(submit("file:///tmp/test.html", form(true)).is_err());
    }

    #[test]
    fn form_queries_precede_the_destination_fragment() {
        let base = "https://example.org/dir/index.html";
        let request = |action: &str, post, data: &[u8]| {
            submit(base, Submission {
                action: action.into(),
                post,
                encoded: data.to_vec(),
            })
            .unwrap()
        };
        let get = request("find#top", false, b"q=word+pair");
        let empty = request("find?old=1#top", false, b"");
        let post = request("find?old=1#top", true, b"q=word+pair");
        assert_eq!(post.method, Method::Post);
        assert_eq!(post.url.as_str(), "https://example.org/dir/find?old=1#top");
        assert_eq!(post.body, b"q=word+pair");
        assert_eq!(get.method, Method::Get);
        assert!(get.body.is_empty() && empty.body.is_empty());
        assert_eq!(
            (get.url.as_str(), empty.url.as_str()),
            ("https://example.org/dir/find?q=word+pair#top", "https://example.org/dir/find#top")
        );
    }

    #[test]
    fn redirect_replaces_only_the_current_history_destination() {
        use stele::browser::History;
        use stele::fetch::Url;

        let first = Url::new("https://example.org/first");
        let final_url = Url::new("https://example.org/final");
        let last = Url::new("https://example.org/last");
        let mut history = History::new(first.clone());
        history.navigate(Url::new("https://example.org/redirect"));
        history.navigate(last.clone());
        assert!(history.back());
        history.replace_current(final_url.clone());
        assert_eq!(history.current(), &final_url);
        assert!(history.back());
        assert_eq!(history.current(), &first);
        assert!(!history.back(), "the redirect must not add an entry");
        assert!(history.forward());
        assert_eq!(history.current(), &final_url);
        assert!(history.forward(), "a redirect must preserve forward history");
        assert_eq!(history.current(), &last);
        assert!(!history.forward());
    }

    #[test]
    fn redirects_set_the_asset_base_and_missing_images_are_recoverable() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;
        use std::thread;
        use std::time::{Duration, Instant};

        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", server.local_addr().unwrap());
        server.set_nonblocking(true).unwrap();
        let requests = thread::spawn(move || {
            let mut paths = Vec::new();
            let deadline = Instant::now() + Duration::from_secs(5);
            while paths.len() < 4 && Instant::now() < deadline {
                let (mut peer, _) = match server.accept() {
                    Ok(pair) => pair,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Err(e) => panic!("fixture server: {e}"),
                };
                peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                let mut input = BufReader::new(&peer);
                let mut request = String::new();
                input.read_line(&mut request).unwrap();
                let path = request.split_whitespace().nth(1).unwrap().to_string();
                for line in input.lines() {
                    if line.unwrap().is_empty() {
                        break;
                    }
                }
                let (status, headers, body) = match path.as_str() {
                    "/start" => ("302 Found", "Location: /dir/page.html", ""),
                    "/dir/page.html" => ("200 OK", "Content-Type: text/html", "<!doctype html><link rel=stylesheet href='theme.css'><body><main></main><img src=absent.png>"),
                    "/dir/theme.css" => ("200 OK", "Content-Type: text/css", "body{margin:0}main{background:#123456;width:120px;height:96px}"),
                    _ => ("404 Not Found", "Content-Type: text/plain", "gone"),
                };
                paths.push(path);
                write!(peer, "HTTP/1.1 {status}\r\n{headers}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
            paths
        });
        let mut page = open(&format!("{origin}/start"), 320, 240).unwrap();
        assert_eq!(page.document().base(), format!("{origin}/dir/page.html"));
        page.finish_loading().unwrap();
        assert_eq!(page.draw().unwrap().get(50, 50), Some(0x123456));
        let paths = requests.join().unwrap();
        assert_eq!(&paths[..2], &["/start", "/dir/page.html"]);
        assert!(paths.contains(&"/dir/theme.css".to_string()), "{paths:?}");
        assert!(paths.contains(&"/dir/absent.png".to_string()), "{paths:?}");
    }
}

#[test]
fn button_captions_honor_author_labels_and_submit_defaults() {
    let dir = std::env::temp_dir().join(format!("stele-r11-buttons-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("buttons.html");
    let output = dir.join("buttons.png");
    let render = |control: &str| {
        fs::write(&source, format!("<!doctype html><body>{control}</body>")).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_stele"))
            .args(["--headless", "--dump-png"])
            .arg(&source)
            .arg(&output)
            .output()
            .unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        let bytes = fs::read(&output).unwrap();
        fs::remove_file(&output).unwrap();
        bytes
    };
    let aria = render("<button type=button aria-label=Theme></button>");
    let text = render("<button type=button>Theme</button>");
    let other = render("<button type=button>Light</button>");
    let empty = render("<input type=button>");
    let explicit_empty = render("<input type=button value=''>");
    let submit = render("<form><input type=submit></form>");
    let explicit_submit = render("<form><input type=submit value=Submit></form>");
    fs::remove_file(source).unwrap();
    fs::remove_dir(dir).unwrap();
    assert!(text != other, "distinct five-letter labels must paint different pixels");
    assert!(aria == text, "aria-label must supply the empty button's caption");
    assert!(empty == explicit_empty, "a plain button has no default caption");
    assert!(submit == explicit_submit, "a form submit input defaults to Submit");
}

#[test]
fn explicit_color_scheme_sets_both_root_attributes_before_cascade() {
    let dir = std::env::temp_dir().join(format!("stele-r11-scheme-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("scheme.html");
    let output = dir.join("scheme.png");
    let render = |attributes: &str, flags: &[&str]| {
        let html = format!(
            r#"<!doctype html><html {attributes}><head><style>
            body {{ margin: 0 }}
            main {{ width: 80px; height: 80px; background: #ffffff }}
            html[data-theme="author"][data-mode="author"] main {{ background: #338844 }}
            html[data-theme="light"][data-mode="light"] main {{ background: #abcdef }}
            html[data-theme="dark"][data-mode="dark"] main {{ background: #123456 }}
            </style></head><body><main></main></body></html>"#
        );
        fs::write(&source, html).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_stele"))
            .arg("--headless")
            .args(flags)
            .arg("--dump-png")
            .arg(&source)
            .arg(&output)
            .output()
            .unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        let mut reader = png::Decoder::new(fs::File::open(&output).unwrap()).read_info().unwrap();
        let mut bytes = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut bytes).unwrap();
        assert_eq!(info.color_type, png::ColorType::Rgba);
        assert!(info.width > 40 && info.height > 40);
        let offset = (40 * info.width as usize + 40) * 4;
        fs::remove_file(&output).unwrap();
        <[u8; 4]>::try_from(&bytes[offset..offset + 4]).unwrap()
    };
    let author = "data-theme='author' data-mode='author'";
    let default = render("", &[]);
    let preserved = render(author, &[]);
    let light = render(author, &["--color-scheme", "light"]);
    let dark = render(author, &["--color-scheme", "dark"]);
    fs::remove_file(source).unwrap();
    fs::remove_dir(dir).unwrap();
    assert_eq!(default, [255, 255, 255, 255]);
    assert_eq!(preserved, [0x33, 0x88, 0x44, 255]);
    assert_eq!(light, [0xab, 0xcd, 0xef, 255]);
    assert_eq!(dark, [0x12, 0x34, 0x56, 255]);
}

#[test]
fn full_page_capture_paints_inline_and_floated_images_below_the_first_band() {
    let output = std::env::temp_dir().join(format!("stele-r11-images-{}.png", std::process::id()));
    let result = Command::new(env!("CARGO_BIN_EXE_stele"))
        .args(["--headless", "--dump-png", "fixtures/kitchen-sink.html"])
        .arg(&output)
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let mut reader = png::Decoder::new(fs::File::open(&output).unwrap()).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut bytes).unwrap();
    fs::remove_file(output).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    let lower = &bytes[600 * info.width as usize * 4..info.buffer_size()];
    let count = |rgba: [u8; 4]| lower.chunks_exact(4).filter(|p| *p == rgba).count();
    assert_eq!(
        (count([30, 60, 220, 255]), count([220, 30, 30, 255])),
        (16 * 16, 48 * 48),
        "expected the author's blue GIF and red PNG in the lower bands"
    );
}

#[test]
fn collapsed_table_spans_share_one_terminal_border() {
    let result = Command::new(env!("CARGO_BIN_EXE_stele"))
        .args(["--headless", "--dump-text", "fixtures/kitchen-sink.html"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let text = String::from_utf8(result.stdout).unwrap();
    let table: Vec<_> = text.lines().skip_while(|line| !line.contains("Item") || !line.contains("Qty"))
        .take_while(|line| line.starts_with(['┌', '│', '└']))
        .collect();
    assert_eq!(table.len(), 7, "{table:?}");
    for line in table {
        let mut previous_edge = false;
        for c in line.chars() {
            let edge = matches!(c, '┌' | '┐' | '└' | '┘' | '│' | '┼' | '┤' | '├');
            assert!(!(edge && previous_edge), "duplicate collapsed border: {line}");
            previous_edge = edge;
        }
    }
}

#[test]
fn single_row_select_paints_only_the_selected_option() {
    let dir = std::env::temp_dir().join(format!("stele-r11-select-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("select.html");
    let output = dir.join("select.png");
    let render = |chosen: &str, following: &str| {
        let html = format!(
            "<!doctype html><form><select><option>Red</option>\
             <option selected>{chosen}</option><option>{following}</option></select></form>"
        );
        fs::write(&source, html).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_stele"))
            .args(["--headless", "--dump-png"])
            .arg(&source)
            .arg(&output)
            .output()
            .unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        let mut reader = png::Decoder::new(fs::File::open(&output).unwrap()).read_info().unwrap();
        let mut bytes = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut bytes).unwrap();
        bytes.truncate(info.buffer_size());
        fs::remove_file(&output).unwrap();
        (info.width, info.height, bytes)
    };
    let green = render("Green", "Blue");
    let changed_hidden = render("Green", "Gold");
    let changed_selected = render("Amber", "Blue");
    fs::remove_file(source).unwrap();
    fs::remove_dir(dir).unwrap();
    assert!(green != changed_selected, "the selected option must be visible");
    assert!(green == changed_hidden, "a closed single-row select leaked the next option");
}

#[test]
fn png_stats_report_css_counts_and_lodestone_timings_on_stderr() {
    let dir = std::env::temp_dir().join(format!("stele-r11-png-stats-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("stats.html");
    let output = dir.join("stats.png");
    fs::write(
        &source,
        "<!doctype html><style>p { unknown-one: 1; color: red; unknown-two: 2; } @import url(unused.css);</style><p>hi</p>",
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_stele"))
        .args(["--headless", "--dump-png"])
        .arg(&source)
        .arg(&output)
        .arg("--stats")
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{report}");
    assert!(result.stdout.is_empty());
    assert!(fs::read(&output).unwrap().starts_with(b"\x89PNG\r\n\x1a\n"));
    fs::remove_file(source).unwrap();
    fs::remove_file(output).unwrap();
    fs::remove_dir(dir).unwrap();
    assert!(report.lines().any(|line| line.starts_with("lodestone page=1 ")
        && line.contains("preview_us=") && line.contains("paint_us=")), "{report}");
    assert!(report.lines().any(|line| line ==
        "stele --stats: 2 ignored declarations, 1 ignored at-rule, 0 media blocks, 0 missing glyphs"
    ), "{report}");
}

#[test]
fn headless_png_falls_back_to_white_for_unavailable_pages_but_reports_write_failures() {
    let dir = std::env::temp_dir().join(format!("stele-r11-fallback-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let output = dir.join("fallback.png");
    let render = |source: &str, destination: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_stele"))
            .args(["--headless", "--dump-png", source])
            .arg(destination)
            .arg("--stats")
            .output()
            .unwrap()
    };
    let absent = dir.join("missing.html");
    for source in [absent.to_str().unwrap(), "ftp://example.invalid/page", "fixtures/frames.html"] {
        let result = render(source, &output);
        let report = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "{source}: {report}");
        assert!(result.stdout.is_empty());
        assert!(report.lines().any(|line| line ==
            "stele --stats: 0 ignored declarations, 0 ignored at-rules, 0 media blocks, 0 missing glyphs"),
            "{source}: {report}");
        let mut reader = png::Decoder::new(fs::File::open(&output).unwrap()).read_info().unwrap();
        let mut bytes = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut bytes).unwrap();
        assert_eq!((info.width, info.height), (1, 1), "{source}");
        assert_eq!(info.color_type, png::ColorType::Rgba);
        assert_eq!(&bytes[..info.buffer_size()], &[255, 255, 255, 255], "{source}");
        fs::remove_file(&output).unwrap();
    }
    let failed = render(absent.to_str().unwrap(), &dir);
    assert!(!failed.status.success(), "destination is a directory");
    assert!(!failed.stderr.is_empty(), "write failure must be reported");
    fs::remove_dir(dir).unwrap();
}

#[test]
fn screenshot_bands_paint_a_fixed_tile_only_once() {
    let dir = std::env::temp_dir().join(format!("stele-r11-fixed-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("fixed.html");
    let output = dir.join("page.png");
    fs::write(&source, "<!doctype html><style>body{margin:0}main{height:1300px;background:white}aside{position:fixed;top:15px;left:600px;width:20px;height:12px;background:red}</style><main><aside></aside></main>").unwrap();
    for height in [1300, 1200] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_stele"));
        cmd.args(["--headless", "--dump-png"]);
        if height == 1200 {
            cmd.args(["--viewport-height", "1200"]);
        }
        let result = cmd.arg(&source).arg(&output).output().unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        let mut reader = png::Decoder::new(fs::File::open(&output).unwrap()).read_info().unwrap();
        let mut bytes = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut bytes).unwrap();
        fs::remove_file(&output).unwrap();
        assert_eq!((info.width, info.height), (800, height));
        assert_eq!(info.color_type, png::ColorType::Rgba);
        let red: Vec<_> = bytes[..info.buffer_size()].chunks_exact(4).enumerate()
            .filter(|(_, p)| *p == [255, 0, 0, 255])
            .map(|(i, _)| (i % 800, i / 800))
            .collect();
        let expected: Vec<_> = (15..27).flat_map(|y| (600..620).map(move |x| (x, y))).collect();
        assert_eq!(red.len(), 240, "fixed tile pixel count at height {height}");
        assert_eq!(red, expected, "fixed tile coordinates at height {height}");
    }
    fs::remove_file(source).unwrap();
    fs::remove_dir(dir).unwrap();
}

/// R11-AC-4: hold the document worker in an image fetch across a resize.
/// Run explicitly on the X11 gate, which has the display tools.
#[test]
#[ignore = "requires xvfb-run, xdotool and xwd"]
fn x11_resize_keeps_page_until_reflow() {
    let status = Command::new("xvfb-run")
        .args(["-a", "-s", "-screen 0 1600x1200x24", "python3", "-I", "-c"])
        .arg(r#"
import socket, struct, subprocess as sp, sys, time

def request(path):
    peer, _ = server.accept()
    peer.settimeout(5)
    headers = b''
    while b'\r\n\r\n' not in headers:
        chunk = peer.recv(4096)
        assert chunk
        headers += chunk
    assert headers.split()[1] == path, headers
    return peer

def wait_frame(ready):
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        data = sp.check_output(['xwd', '-silent', '-id', window], timeout=5)
        w, h = struct.unpack_from('>II', data, 16)
        # Xvfb depth 24, packed into little-endian 32-bit pixels after the colormap.
        def pixel(x, y):
            return struct.unpack_from('<I', data, 4*(y*w+x-w*h))[0] & 0xffffff
        if ready(w, h, pixel):
            return w, h, pixel
        time.sleep(.02)
    raise AssertionError(f'timed out waiting for paint at {w}x{h}')

with socket.create_server(('127.0.0.1', 0)) as server:
    server.settimeout(10)
    url = f'http://127.0.0.1:{server.getsockname()[1]}/'
    browser = sp.Popen([sys.argv[1], '--x11', url])
    try:
        with request(b'/') as page:
            page.sendall(b'HTTP/1.0 200 OK\r\nContent-Type: text/html\r\n\r\n'
                         b'<!doctype html><style>body{margin:0}main{height:200px;background:#123456}</style>'
                         b'<main></main><img src="/slow.png">')
        with request(b'/slow.png') as image:
            window = sp.check_output(['xdotool', 'search', '--onlyvisible', '--name', '^stele$'],
                                     timeout=5, text=True).strip()
            ink = 0x123456
            w, h, before = wait_frame(lambda w,h,p: p(100,100) == ink)
            bar = before(w-10,h-5)
            sp.check_call(['xdotool', 'windowsize', window, str(w+100), str(h+100)], timeout=5)
            # Geometry alone can change before the shell redraws its bottom strip.
            _, _, pending = wait_frame(lambda x,y,p: (x,y) == (w+100,h+100) and p(x-10,y-5) == bar)
            assert pending(100,100) == ink, f'page cleared during resize: {pending(100,100):06x}'
            assert pending(w+50,100) == pending(w-10,h-5) == 0xffffff
            image.sendall(b'HTTP/1.0 404 Not Found\r\n\r\n')
        wait_frame(lambda x,y,p: p(w+50,100) == ink)
    finally:
        browser.kill()
        browser.wait()
"#)
        .arg(env!("CARGO_BIN_EXE_stele"))
        .status()
        .unwrap();
    assert!(status.success(), "R11-AC-4 X11 resize failed: {status}");
}

/// R11-AC-3: a tall viewport must include the blank paper below a short page.
#[test]
fn short_page_fills_5000px_viewport_with_opaque_white_below_content() {
    let dir = std::env::temp_dir().join(format!("stele-r11-tall-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("short.html");
    let output = dir.join("page.png");
    fs::write(&source, "<!doctype html><style>body{margin:0}main{height:96px;background:#123456}</style><main></main>").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_stele"))
        .args(["--headless", "--dump-png", "--viewport-height", "5000"])
        .arg(&source)
        .arg(&output)
        .output()
        .unwrap();
    fs::remove_file(source).unwrap();
    let png = fs::read(&output);
    if png.is_ok() {
        fs::remove_file(output).unwrap();
    }
    fs::remove_dir(dir).unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));

    let png = png.unwrap();
    let mut reader = png::Decoder::new(&png[..]).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut bytes).unwrap();
    assert_eq!((info.width, info.height), (800, 5000));
    assert_eq!(info.color_type, png::ColorType::Rgba);
    assert_eq!(&bytes[..4], &[0x12, 0x34, 0x56, 255]);
    let last_row = &bytes[info.buffer_size() - info.line_size..info.buffer_size()];
    for (x, pixel) in last_row.chunks_exact(4).enumerate() {
        assert_eq!(pixel, &[255, 255, 255, 255], "final row at x={x}");
    }
}

// R11-AC-3/4. One control at the origin. Stay inside the frame and clear of
// the select arrow so only the caption can supply the foreground pixels.
fn check_form_palette(tag: &str, css: &str, fill: [u8; 3]) {
    let dir = std::env::temp_dir().join(format!("stele-palette-{tag}-{}", std::process::id()));
    let source = dir.join("control.html");
    let output = dir.join("control.png");
    let label = if tag == "select" { "<option>MMMM</option>" } else { "MMMM" };
    for style in ["", css] {
        fs::create_dir_all(&dir).unwrap();
        fs::write(&source, format!(
            "<!doctype html><style>body{{margin:0;background:#342040;--text:#fff1d6}}\
             {tag}{{display:block;margin:0;width:160px;height:36px;{style}}}</style>\
             <body><{tag}>{label}</{tag}>"
        )).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_stele"))
            .args(["--headless", "--dump-png"])
            .arg(&source).arg(&output).output().unwrap();
        let png = fs::read(&output);
        if png.is_ok() {
            fs::remove_file(&output).unwrap();
        }
        fs::remove_file(&source).unwrap();
        fs::remove_dir(&dir).unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        let png = png.unwrap();
        let mut reader = png::Decoder::new(&png[..]).read_info().unwrap();
        let mut bytes = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut bytes).unwrap();
        assert_eq!(info.color_type, png::ColorType::Rgba);
        let (background, text): ([u8; 3], [u8; 3]) = if style.is_empty() {
            match tag {
                "button" => ([0xc0; 3], [0; 3]),
                "select" => ([0, 0, 0x80], [0xff; 3]), // Selected row
                "textarea" => ([0xff; 3], [0; 3]),
                _ => panic!("unknown control {tag}"),
            }
        } else {
            (fill, [0xff, 0xf1, 0xd6])
        };
        let mut bg = 0;
        let mut ink = 0;
        for row in bytes.chunks_exact(info.line_size).skip(4).take(28) {
            for p in row[4 * 4..136 * 4].chunks_exact(4) {
                bg += (p[..3] == background) as usize;
                ink += (p[..3] == text) as usize;
            }
        }
        assert!(bg > 3000 && ink >= 8, "{tag} [{style}] background={bg}, text={ink}");
    }
}

#[test]
fn form_palette_textarea() {
    check_form_palette("textarea", "background:#26141f;color:#fff1d6", [38, 20, 31]);
}

#[test]
fn form_palette_button() {
    check_form_palette("button", "background:#1d2430;color:var(--text)", [29, 36, 48]);
    check_form_palette("button", "background:transparent;color:var(--text)", [52, 32, 64]);
}

#[test]
fn form_palette_select() {
    check_form_palette("select", "background:#1d2430;color:var(--text)", [29, 36, 48]);
    check_form_palette("select", "background:#26141f;color:#fff1d6", [38, 20, 31]);
}

// Lodestone permits one live document per process. Isolate each view from
// the redirect test and other views when libtest runs two workers.
fn form_palette_view(html: &str, check: impl FnOnce(lodestone::View<'static>)) {
    let thread = std::thread::current();
    let name = thread.name().unwrap();
    if std::env::var("STELE_PALETTE_CASE").as_deref() != Ok(name) {
        let run = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env("STELE_PALETTE_CASE", name)
            .output().unwrap();
        let report = String::from_utf8_lossy(&run.stdout);
        assert!(run.status.success() && report.contains("1 passed"), "{report}{}", String::from_utf8_lossy(&run.stderr));
        return;
    }
    let doc = lodestone::Document::html(html, lodestone::Viewport::new(240, 120)).unwrap();
    check(lodestone::View::new(doc).unwrap());
}

/// R11-AC-3: ordinary button text must contribute exactly one widget caption.
#[test]
fn form_palette_transparent_button_single_caption() {
    use protolith::{canvas::Canvas, font::{Font, Terminus}};
    form_palette_view(
        "<!doctype html><style>body{background:#1d2430}button{display:block;width:160px;height:36px;         border:0;padding:0;background:transparent;color:#fff1d6;text-align:left}</style><button>Hide</button>",
        |mut view| {
            let mut reference = Canvas::new(160, 36);
            Terminus::REGULAR_16.draw(&mut reference, "Hide", 0, 0, 0xfff1d6);
            let ink = |c: &Canvas| c.pixels().iter().filter(|&&p| p == 0xfff1d6).count();
            assert_eq!(ink(view.draw().unwrap()), ink(&reference), "Hide glyph pixels");
        },
    );
}

/// R11-AC-4: Tab must visibly mark both controls even on the native shadow gray.
#[test]
fn form_palette_keyboard_focus_contrasts_with_gray() {
    use protolith::x11::{Event, Key, WindowId};
    form_palette_view(
        "<!doctype html><style>button,select{display:block;width:160px;height:36px;         border:0;background:#808080;color:white}</style><button>Hide</button><select><option>A</option></select>",
        |mut view| {
            view.draw().unwrap();
            let rects: Vec<_> = view.control_rects().collect();
            assert_eq!(rects.len(), 2);
            for r in rects {
                let x = r.x as u32 + r.width / 2;
                let y = r.y as u32 + 2;
                assert_eq!(view.canvas().get(x, y), Some(0x808080));
                view.handle(&Event::Key {
                    window: WindowId::from_xid(1), key: Key::Tab, keysym: 0, keycode: 0,
                    pressed: true, repeat: false, modifiers: Default::default(),
                }).unwrap();
                assert!(view.control_focused());
                let ring = view.draw().unwrap().get(x, y).unwrap();
                assert_ne!(ring, 0x808080, "invisible focus at {r:?}");
            }
        },
    );
}

/// R11-AC-4: wrapping an unstyled button caption in a span keeps the native face.
#[test]
fn form_palette_unstyled_nested_button_keeps_native_face() {
    form_palette_view(
        "<!doctype html><style>body{background:#1d2430}</style><button><span>Save</span></button>",
        |mut view| {
            let canvas = view.draw().unwrap();
            let face = canvas.pixels().iter().filter(|&&p| p == 0xc0c0c0).count();
            assert!(face > 300, "native button face has only {face} pixels");
        },
    );
}

/// R11-AC-3: hidden controls leave the strip blank, but a descendant can opt back in.
#[test]
fn form_palette_hidden_controls_respect_visibility_override() {
    form_palette_view(
        r#"<!doctype html><style>
        body{margin:0;background:#141922}header{height:60px}
        body.starting :is(header label,#views,footer){visibility:hidden}
        button,select{background:#1d2430;color:#fff1d6}
        footer button{visibility:visible}
        </style><body class="starting"><header>
        <span id="views"><button>Scene</button></span>
        <label><select><option>View</option></select></label>
        </header><footer><button>Show</button></footer>"#,
        |mut view| {
            let canvas = view.draw().unwrap();
            let (strip, footer) = canvas.pixels().split_at(240 * 60);
            assert!(strip.iter().all(|&p| p == 0x141922), "hidden controls painted");
            assert!(footer.contains(&0xfff1d6), "visible button caption missing");
        },
    );
}

/// R11-AC-4: the first Tab skips the hidden header button and focuses Show.
#[test]
fn form_palette_tab_skips_hidden_button() {
    use protolith::x11::{Event, Key, WindowId};
    form_palette_view(
        "<!doctype html><style>
        body{margin:0}header,footer{visibility:hidden}header{height:60px}
        button{display:block;width:160px;height:36px;border:0;background:#1d2430;color:white}
        footer button{visibility:visible}
        </style><header><button>Scene</button></header><footer><button>Show</button></footer>",
        |mut view| {
            view.draw().unwrap();
            let r = view.control_rects()
                .find(|r| r.width > 0 && r.height > 0)
                .expect("Show must have a visible button rect");
            assert!(r.y >= 60, "first visible button must be below the hidden header: {r:?}");
            let x = r.x as u32 + r.width / 2;
            let y = r.y as u32 + 2;
            assert_eq!(view.canvas().get(x, y), Some(0x1d2430));
            view.handle(&Event::Key {
                window: WindowId::from_xid(1), key: Key::Tab, keysym: 0, keycode: 0,
                pressed: true, repeat: false, modifiers: Default::default(),
            }).unwrap();
            assert!(view.control_focused());
            assert_ne!(view.draw().unwrap().get(x, y).unwrap(), 0x1d2430, "Show lacks focus");
        },
    );
}

/// R11-AC-4: clicking a visible label cannot focus its hidden field.
#[test]
fn form_palette_label_click_skips_hidden_field() {
    use protolith::x11::{Event, MouseButton, WindowId};
    form_palette_view(
        "<!doctype html><label for=q style='color:#123456'>Search</label>\
         <input id=q style='visibility:hidden'>",
        |mut view| {
            let ink = view.draw().unwrap().pixels().iter()
                .position(|&p| p == 0x123456).expect("visible Search label");
            let (x, y) = ((ink % 240) as i32, (ink / 240) as i32);
            for pressed in [true, false] {
                view.handle(&Event::Button {
                    window: WindowId::from_xid(1), button: MouseButton::Left, pressed,
                    x, y, root_x: x, root_y: y, modifiers: Default::default(), time: 0,
                }).unwrap();
            }
            assert!(!view.control_focused(), "label focused the hidden field");
        },
    );
}

/// R11-AC-3: transparent caption ink leaves the button interior untouched.
#[test]
fn form_palette_transparent_foreground_hides_caption() {
    form_palette_view(
        "<!doctype html><button style='display:block;width:160px;height:36px;\
         border:0;background:#1d2430;color:transparent'>Hide</button>",
        |mut view| {
            view.draw().unwrap();
            let r = view.control_rects().next().expect("button");
            let (x, y) = (r.x as u32, r.y as u32);
            assert!((4..r.height - 4).all(|dy| (4..r.width - 4).all(|dx|
                view.canvas().get(x + dx, y + dy) == Some(0x1d2430)
            )), "transparent caption painted over the button face");
        },
    );
}

/// R11-AC-3/4: reverting the only author color restores the native button face.
#[test]
fn form_palette_reverted_color_keeps_native_face() {
    form_palette_view(
        "<!doctype html><style>button{color:red;color:revert}</style><button>Save</button>",
        |mut view| {
            let canvas = view.draw().unwrap();
            let face = canvas.pixels().iter().filter(|&&p| p == 0xc0c0c0).count();
            assert!(face > 300, "reverted button face has only {face} native pixels");
        },
    );
}

fn headless_pixels(tag: &str, html: &str) -> impl Fn(usize, usize) -> [u8; 4] {
    let source = std::env::temp_dir().join(format!("stele-r11-{tag}-{}.html", std::process::id()));
    let output = source.with_extension("png");
    fs::write(&source, html).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_stele"))
        .args(["--headless", "--dump-png", "--viewport-height", "600"])
        .arg(&source)
        .arg(&output)
        .output()
        .unwrap();
    fs::remove_file(source).unwrap();
    let png = fs::read(&output);
    if png.is_ok() {
        fs::remove_file(output).unwrap();
    }
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let png = png.unwrap();
    let mut reader = png::Decoder::new(&png[..]).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut bytes).unwrap();
    assert_eq!((info.width, info.height), (800, 600));
    assert_eq!(info.color_type, png::ColorType::Rgba);
    move |x, y| bytes[(y * 800 + x) * 4..][..4].try_into().unwrap()
}

/// R11-AC-3: each bare grid name spans its paired start and end lines.
#[test]
fn comparison_grid_named_columns_and_rows() {
    let pixel = headless_pixels("grid", r#"<!doctype html><style>
        body{margin:0}
        main{display:grid;width:320px;background:#ffffff;
             grid-template-columns:80px [panel-start] 80px 80px [panel-end] 80px;
             grid-template-rows:40px [band-start] 40px 40px [band-end] 40px}
        .control{grid-column:4;grid-row:1;background:#123456}
        .item{grid-column:panel;grid-row:band;background:#cc3300}
        </style><main><div class="control"></div><div class="item"></div></main>"#);
    assert_eq!(pixel(280, 20), [0x12, 0x34, 0x56, 255], "numeric control");
    let ink = [0xcc, 0x33, 0, 255];
    let paper = [255; 4];
    assert_eq!([40, 120, 200, 280].map(|x| pixel(x, 60)), [paper, ink, ink, paper], "columns");
    assert_eq!([20, 60, 100, 140].map(|y| pixel(120, y)), [paper, ink, ink, paper], "rows");
}

/// R11-AC-3: the wide ellipse is centered on the bottom edge of the box.
#[test]
fn comparison_ellipse_percentage_radii_and_center() {
    let pixel = headless_pixels("ellipse", r#"<!doctype html><style>
        body{margin:0;background:#228844}
        main{width:400px;height:200px;background:#123456;
             clip-path:ellipse(75% 100% at 50% 100%)}
        </style><main></main>"#);
    let ink = [0x12, 0x34, 0x56, 255];
    let paper = [0x22, 0x88, 0x44, 255];
    assert_eq!(pixel(8, 8), paper, "top corner");
    // At quarter width the arc crosses y = 11.4px.
    assert_eq!(pixel(100, 2), paper, "above arc");
    assert_eq!(pixel(100, 24), ink, "below arc");
    assert_eq!(pixel(200, 199), ink, "bottom center");
    assert_eq!(pixel(8, 199), ink, "bottom left");
    assert_eq!(pixel(391, 199), ink, "bottom right");
}

/// R11-AC-3: a coincident first end resets to auto even when the name repeats.
#[test]
fn comparison_grid_coincident_duplicate_end() {
    let pixel = headless_pixels("grid-duplicate", r#"<!doctype html><style>
        body{margin:0}
        main{display:grid;width:120px;background:#ffffff;
             grid-template-columns:[p-start p-end] 40px 40px [p-end] 40px;
             grid-template-rows:40px}
        div{grid-column:p;grid-row:1;background:#cc3300}
        </style><main><div></div></main>"#);
    let ink = [0xcc, 0x33, 0, 255];
    let paper = [255; 4];
    assert_eq!([0, 39, 40, 79, 100].map(|x| pixel(x, 20)),
               [ink, ink, paper, paper, paper], "only the first track");
}

/// R11-AC-3: a zero horizontal radius clips the entire block.
#[test]
fn comparison_ellipse_zero_horizontal_radius() {
    let pixel = headless_pixels("ellipse-zero", r#"<!doctype html><style>
        body{margin:0;background:#228844}
        div{width:300px;height:100px;background:#123456}
        .clipped{clip-path:ellipse(0% 100% at 50% 100%)}
        </style><div class="clipped"></div><div></div>"#);
    let paper = [0x22, 0x88, 0x44, 255];
    assert_eq!(pixel(150, 150), [0x12, 0x34, 0x56, 255], "unclipped control");
    assert_eq!(pixel(310, 50), paper, "background control");
    assert_eq!(pixel(150, 50), paper, "block center");
    assert_eq!(pixel(150, 99), paper, "just inside the bottom center");
}

/// R11-AC-3: step down from the next width only when its estimated pixels exceed the cap.
#[test]
fn comparison_srcset_width_respects_decode_budget() {
    // Keep the actual PNGs tiny so the colors identify selection independently of decoding.
    let assets = format!("stele-r11-srcset-{}", std::process::id());
    let dir = std::env::temp_dir().join(&assets);
    fs::create_dir(&dir).unwrap();
    let red = [255, 0, 0, 255];
    let green = [0, 255, 0, 255];
    let blue = [0, 0, 255, 255];
    for (name, color) in [("red", red), ("green", green), ("blue", blue)] {
        let file = fs::File::create(dir.join(format!("{name}.png"))).unwrap();
        let mut encoder = png::Encoder::new(file, 16, 9);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&color.repeat(16 * 9)).unwrap();
    }

    let html = format!(r#"<!doctype html><style>
        body{{margin:0}}
        img{{display:block;width:200px;height:100px}}
        </style>
        <img width="2560" height="1440" sizes="100vw" src="{assets}/red.png"
             srcset="{assets}/red.png 520w, {assets}/green.png 768w, {assets}/blue.png 1536w">
        <img width="1024" height="576" sizes="100vw" src="{assets}/red.png"
             srcset="{assets}/red.png 520w, {assets}/green.png 768w, {assets}/blue.png 960w">"#);
    let pixel = headless_pixels("srcset-width", &html);
    fs::remove_dir_all(dir).unwrap();

    assert_eq!(pixel(100, 150), blue, "960×540 fits, keep the next width above 800w");
    assert_eq!(pixel(100, 50), green, "1536×864 exceeds 1,048,576 pixels, prefer 768w");
}

/// R11-AC-3: the area's implicit p-end at line 3 precedes the explicit one at line 4.
#[test]
fn comparison_grid_named_area_end_collision() {
    let pixel = headless_pixels("grid-area", r#"<!doctype html><style>
        body{margin:0}
        main{display:grid;width:120px;background:#ffffff;
             grid-template-columns:40px 40px 40px [p-end];
             grid-template-rows:40px;grid-template-areas:"p p ."}
        div{grid-column:p / p;grid-row:1;background:#cc3300}
        </style><main><div></div></main>"#);
    let ink = [0xcc, 0x33, 0, 255];
    assert_eq!([20, 60, 100].map(|x| pixel(x, 20)), [ink, ink, [255; 4]], "area spans two tracks");
}

/// R11-AC-3: percentage ellipses use the offset border box, including padding.
#[test]
fn comparison_ellipse_offset_padded_box() {
    let pixel = headless_pixels("ellipse-offset", r#"<!doctype html><style>
        body{margin:0;background:#228844}
        main{margin-left:100px;width:100px;height:60px;padding:20px;background:#123456;
             clip-path:ellipse(50% 50% at 50% 50%)}
        </style><main></main>"#);
    let ink = [0x12, 0x34, 0x56, 255];
    assert_eq!(pixel(105, 5), [0x22, 0x88, 0x44, 255], "clipped corner");
    assert_eq!(pixel(230, 50), ink, "right padding");
    assert_eq!(pixel(170, 90), ink, "bottom padding");
}
