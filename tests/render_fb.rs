//! R08 (protolith fbdev) tests of `--render-fb`. The first test pins H05-AC-20's
//! part "`--render-fb` failure exits 1" with the `stele: no framebuffer
//! (/dev/fb0):` stderr line; it passes on today's binary and must keep passing.

use std::process::Command;

#[test]
fn r08_h05_ac20_render_fb_failure_exits_1_with_no_framebuffer_line() {
    let dir = std::env::temp_dir().join(format!("R08-render-fb-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    let missing = dir.join("no-such-page.html");

    let out = Command::new(env!("CARGO_BIN_EXE_stele"))
        .arg("--headless")
        .arg("--render-fb")
        .arg(&missing)
        .env("STELE_FB_SYSFS", dir.join("absent-sysfs"))
        .env("STELE_FB_DEVICE", dir.join("absent-device"))
        .output()
        .expect("run stele");
    let _ = std::fs::remove_dir_all(&dir);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "H05-AC-20: exit status; stderr: {stderr}");
    assert!(
        stderr.lines().any(|l| l.starts_with("stele: no framebuffer (/dev/fb0):")),
        "H05-AC-20: no-framebuffer stderr line; stderr: {stderr}"
    );
}

// ---- R08 slice 1: `--render-fb` on a fake fbdev framebuffer ----

use std::path::{Path, PathBuf};

const STELE: &str = env!("CARGO_BIN_EXE_stele");

/// A decoded render: tightly packed RGB triples, `w * h * 3` bytes.
struct Rgb {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Scratch {
        let d = std::env::temp_dir().join(format!("R08-{}-{}", std::process::id(), test));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("create scratch dir");
        Scratch(d)
    }
    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures").join(name)
}

/// The `--dump-png` render of `fixtures/basic.html` (width 800), as RGB.
fn reference_render(s: &Scratch) -> Rgb {
    let png_path = s.path("ref.png");
    let out = Command::new(STELE)
        .arg("--headless")
        .arg("--dump-png")
        .arg(fixture("basic.html"))
        .arg(&png_path)
        .output()
        .expect("run stele --dump-png");
    assert!(
        out.status.success(),
        "reference --dump-png failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut dec = png::Decoder::new(std::fs::File::open(&png_path).expect("open ref png"));
    dec.set_transformations(png::Transformations::EXPAND);
    let mut rd = dec.read_info().expect("png header");
    let mut buf = vec![0u8; rd.output_buffer_size()];
    let info = rd.next_frame(&mut buf).expect("png frame");
    assert_eq!(info.bit_depth, png::BitDepth::Eight, "reference png bit depth");
    let (w, h) = (info.width as usize, info.height as usize);
    assert_eq!(w, 800, "reference png width");
    let n = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        other => panic!("unexpected png colour type {other:?}"),
    };
    let mut px = Vec::with_capacity(w * h * 3);
    for i in 0..w * h {
        let p = &buf[i * n..i * n + n];
        match n {
            3 | 4 => px.extend_from_slice(&p[..3]),
            _ => px.extend_from_slice(&[p[0], p[0], p[0]]),
        }
    }
    Rgb { w, h, px }
}

/// Expected device bytes: the first `min(rows, img.h)` rows at `y * stride`, rest zero.
fn expected_bytes(img: &Rgb, bpp: usize, stride: usize, rows: usize) -> Vec<u8> {
    let mut dev = vec![0u8; rows * stride];
    for y in 0..rows.min(img.h) {
        for x in 0..img.w {
            let i = (y * img.w + x) * 3;
            let (r, g, b) = (img.px[i], img.px[i + 1], img.px[i + 2]);
            let o = y * stride + x * (bpp / 8);
            if bpp == 32 {
                dev[o..o + 4].copy_from_slice(&[b, g, r, 0]);
            } else {
                let v: u16 = ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3);
                dev[o..o + 2].copy_from_slice(&v.to_le_bytes());
            }
        }
    }
    dev
}

/// Fake sysfs dir + zero-filled device file; returns (sysfs, device).
fn fake_fb(s: &Scratch, w: usize, h: usize, bpp: usize, stride: usize) -> (PathBuf, PathBuf) {
    let sysfs = s.path("sysfs");
    std::fs::create_dir_all(&sysfs).expect("create sysfs dir");
    std::fs::write(sysfs.join("virtual_size"), format!("{w},{h}\n")).expect("virtual_size");
    std::fs::write(sysfs.join("bits_per_pixel"), format!("{bpp}\n")).expect("bits_per_pixel");
    std::fs::write(sysfs.join("stride"), format!("{stride}\n")).expect("stride");
    let dev = s.path("fb-device");
    std::fs::write(&dev, vec![0u8; h * stride]).expect("device file");
    (sysfs, dev)
}

fn run_render_fb(sysfs: &Path, dev: &Path, src: &std::ffi::OsStr) -> std::process::Output {
    Command::new(STELE)
        .arg("--headless")
        .arg("--render-fb")
        .arg(src)
        .env("STELE_FB_SYSFS", sysfs)
        .env("STELE_FB_DEVICE", dev)
        .output()
        .expect("run stele --render-fb")
}

fn assert_device(label: &str, got: &[u8], want: &[u8], stride: usize, bpp: usize) {
    assert_eq!(got.len(), want.len(), "{label}: device file length");
    if let Some(i) = got.iter().zip(want).position(|(a, b)| a != b) {
        let (row, col) = (i / stride, i % stride);
        panic!(
            "{label}: first differing byte at offset {i} (row {row}, byte-in-row {col}, pixel column {}): got {:#04x}, want {:#04x}",
            col / (bpp / 8),
            got[i],
            want[i]
        );
    }
}

fn render_and_compare(test: &str, label: &str, w: usize, h: Option<usize>, extra: usize, bpp: usize, stride: usize) {
    let s = Scratch::new(test);
    let img = reference_render(&s);
    let rows = match h {
        Some(h) => {
            assert!(img.h > h, "{label}: precondition: render ({} rows) taller than {h}", img.h);
            h
        }
        None => img.h + extra,
    };
    let (sysfs, dev) = fake_fb(&s, w, rows, bpp, stride);
    let out = run_render_fb(&sysfs, &dev, fixture("basic.html").as_os_str());
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert!(out.status.success(), "{label}: --render-fb exit {:?}; stderr: {stderr}", out.status.code());
    let got = std::fs::read(&dev).expect("read device");
    let want = expected_bytes(&img, bpp, stride, rows);
    assert_device(label, &got, &want, stride, bpp);
}

#[test]
fn r08_ac1_render_fb_writes_bgrx_rows_padded_to_the_stride() {
    render_and_compare("ac1-bgrx", "R08-AC-1", 800, None, 7, 32, 3328);
}

#[test]
fn r08_ac2_render_fb_writes_rgb565_rows_padded_to_the_stride() {
    render_and_compare("ac2-rgb565", "R08-AC-2", 800, None, 7, 16, 1664);
}

#[test]
fn r08_ac2_render_fb_clips_a_taller_surface_16bpp() {
    render_and_compare("ac2-clip16", "R08-AC-2 clip 16 bpp", 800, Some(100), 0, 16, 1664);
}

#[test]
fn r08_ac2_render_fb_clips_a_taller_surface_32bpp() {
    render_and_compare("ac2-clip32", "R08-AC-2 clip 32 bpp", 800, Some(100), 0, 32, 3328);
}

#[test]
fn r08_ac4_no_framebuffer_prints_the_line_exits_1_and_creates_no_device() {
    let s = Scratch::new("ac4-absent");
    let sysfs = s.path("absent-sysfs");
    let dev = s.path("absent-device");
    let out = run_render_fb(&sysfs, &dev, fixture("basic.html").as_os_str());
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_eq!(out.status.code(), Some(1), "R08-AC-4: exit status; stderr: {stderr}");
    assert!(
        stderr.lines().any(|l| l.starts_with("stele: no framebuffer")),
        "R08-AC-4: no-framebuffer stderr line; stderr: {stderr}"
    );
    assert!(!dev.exists(), "R08-AC-4: the device path must not be created");
}

/// Kept H05-AC-20 parts with a VALID fake 32 bpp framebuffer: the refusal
/// still exits 1 with the line, and the device bytes stay untouched.
fn refused_with_valid_fb(test: &str, src: &std::ffi::OsStr) {
    let s = Scratch::new(test);
    let (sysfs, dev) = fake_fb(&s, 800, 600, 32, 3328);
    let before = std::fs::read(&dev).expect("read device");
    let out = run_render_fb(&sysfs, &dev, src);
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_eq!(out.status.code(), Some(1), "H05-AC-20 ({test}): exit status; stderr: {stderr}");
    assert!(
        stderr.lines().any(|l| l.starts_with("stele: no framebuffer")),
        "H05-AC-20 ({test}): no-framebuffer stderr line; stderr: {stderr}"
    );
    let after = std::fs::read(&dev).expect("read device");
    assert!(before == after, "H05-AC-20 ({test}): device bytes changed");
}

#[test]
fn r08_h05_ac20_valid_fb_frameset_is_refused_untouched() {
    refused_with_valid_fb("h05-frameset", fixture("frames.html").as_os_str());
}

#[test]
fn r08_h05_ac20_valid_fb_missing_file_is_refused_untouched() {
    let missing = std::env::temp_dir().join(format!("R08-{}-missing-src.html", std::process::id()));
    refused_with_valid_fb("h05-missing", missing.as_os_str());
}

#[test]
fn r08_h05_ac20_valid_fb_unsupported_scheme_is_refused_untouched() {
    refused_with_valid_fb("h05-ftp", std::ffi::OsStr::new("ftp://example.com/x"));
}

#[test]
fn r08_reference_render_is_800_wide_and_not_one_flat_colour() {
    let s = Scratch::new("ref-sanity");
    let img = reference_render(&s);
    let first = &img.px[..3];
    assert!(
        img.px.chunks(3).any(|p| p != first),
        "reference render is a single flat colour; the conversion checks would prove nothing"
    );
}

/// Today's `--render-fb` writes the whole `height * stride` buffer from offset 0, so on a
/// framebuffer taller than the page every row below the page is blanked (visible bytes 0).
/// The device is pre-filled with 0xAA; padding bytes are deliberately not asserted.
fn rows_below_short_page(test: &str, label: &str, bpp: usize, stride: usize) {
    let s = Scratch::new(test);
    let img = reference_render(&s);
    let rows = img.h + 50;
    let (sysfs, dev) = fake_fb(&s, 800, rows, bpp, stride);
    std::fs::write(&dev, vec![0xAAu8; rows * stride]).expect("pre-fill device");
    let out = run_render_fb(&sysfs, &dev, fixture("basic.html").as_os_str());
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert!(out.status.success(), "{label}: --render-fb exit {:?}; stderr: {stderr}", out.status.code());
    let got = std::fs::read(&dev).expect("read device");
    assert_eq!(got.len(), rows * stride, "{label}: device file length");
    let want = expected_bytes(&img, bpp, stride, rows);
    let bp = bpp / 8;
    let vis = 800 * bp;
    for y in 0..rows {
        let (g, w) = (&got[y * stride..y * stride + vis], &want[y * stride..y * stride + vis]);
        if let Some(i) = g.iter().zip(w).position(|(a, b)| a != b) {
            panic!(
                "{label}: first differing row {y} (page has {} rows), pixel {}: got {:#04x}, want {:#04x}",
                img.h,
                i / bp,
                g[i],
                w[i]
            );
        }
    }
}

#[test]
fn r08_ac1_rows_below_a_short_page_are_blanked_32bpp() {
    rows_below_short_page("ac1-below32", "R08-AC-1 rows below page 32 bpp", 32, 3328);
}

#[test]
fn r08_ac1_rows_below_a_short_page_are_blanked_16bpp() {
    rows_below_short_page("ac1-below16", "R08-AC-1 rows below page 16 bpp", 16, 1664);
}
