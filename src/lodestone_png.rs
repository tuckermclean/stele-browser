//! Copy Lodestone's composed pixels (including controls) into Stele's PNG and
//! framebuffer surfaces. The document stays live while we scroll through it.
use super::{CHROME_WINDOW_HEIGHT, DEFAULT_PNG_WIDTH, MAX_PNG_HEIGHT};
use lodestone::View;
use std::time::Instant;
use stele::lodestone_host::open_opts;
use stele::{
    backend::{chrome, raster},
    surface::{Color, MemSurface},
};

pub(super) fn write_lodestone_png(
    source: &str,
    path: &str,
    chrome: bool,
    viewport_height: Option<u32>,
    fragment: Option<&str>,
    stats: bool,
    no_bg_images: bool,
) -> Result<(), String> {
    // Full documents have a one-pixel failure surface. A requested viewport
    // or chrome capture must deliver its promised dimensions or fail.
    let full_page = viewport_height.is_none() && !chrome;
    let mut loaded = false;
    let mut counts = super::StatsCounts::default();
    let result = render(
        source,
        |source, width, height, no_bg| {
            stele::lodestone_host::open_with_source(source, width, height, no_bg, |bytes| {
                let possible_frames = bytes.windows(9).any(|part| part.eq_ignore_ascii_case(b"<frameset"));
                if stats || possible_frames {
                    let dom = stele::dom::parser::parse(&String::from_utf8_lossy(bytes));
                    if stele::frames::find_frameset(&dom).is_some() {
                        return Err("frameset has no single page surface".into());
                    }
                    if stats {
                        let sheets = stele::style::collect_author_sheets_for_viewport(
                            &dom, width as f32, stele::style::ColorScheme::Light,
                        );
                        counts = super::aggregate_stats(&sheets);
                    }
                }
                loaded = true;
                Ok(())
            })
        },
        DEFAULT_PNG_WIDTH,
        chrome,
        viewport_height,
        fragment,
        stats,
        no_bg_images,
        |view, width, height, top, rows| {
            if chrome {
                let image = capture_surface(view, width, height, top, rows, true)?;
                std::fs::write(path, raster::encode_png(&image)).map_err(|e| e.to_string())
            } else {
                encode_document(view, width, height, path, viewport_height.is_some())
            }
        },
    );
    if stats {
        let missing = if loaded { stele::text::translit::missing_glyph_count() } else { 0 };
        eprintln!("{}", super::format_stats_line(counts, missing));
    }
    match result {
        Err(_) if full_page && !loaded => std::fs::write(path, super::blank_png()).map_err(|e| e.to_string()),
        other => other,
    }
}

pub(super) fn render_fb_surface_opts(
    source: &str,
    width: u32,
    no_bg_images: bool,
) -> Result<MemSurface, String> {
    render(
        source,
        stele::lodestone_host::open_framebuffer,
        width,
        false,
        None,
        None,
        false,
        no_bg_images,
        |view, width, height, top, rows| capture_surface(view, width, height, top, rows, false),
    )
}

fn render<T>(
    source: &str,
    open: impl FnOnce(&str, u32, u32, bool) -> Result<View<'static>, String>,
    width: u32,
    chrome: bool,
    viewport_height: Option<u32>,
    fragment: Option<&str>,
    stats: bool,
    no_bg_images: bool,
    capture: impl FnOnce(&mut View<'_>, u32, u32, u32, u32) -> Result<T, String>,
) -> Result<T, String> {
    let started = Instant::now();
    let fixed = if chrome {
        Some(CHROME_WINDOW_HEIGHT)
    } else {
        viewport_height
    };
    let window_height = fixed
        .unwrap_or(CHROME_WINDOW_HEIGHT)
        .clamp(1, MAX_PNG_HEIGHT);
    if !(1..=32767).contains(&width) {
        return Err("invalid output width".into());
    }
    let layout = chrome::layout(width, window_height);
    let (page_height, top) = if chrome {
        (layout.viewport.h, layout.viewport.y)
    } else {
        (window_height, 0)
    };
    // Lodestone limits a *single* viewport to 4096 rows and 3840×2160 pixels.
    // Keep the backing store small on the 486 even for full-page captures.
    let band = page_height
        .min(if fixed.is_some() { 4096 } else { CHROME_WINDOW_HEIGHT })
        .min(3840 * 2160 / width);
    let _guard = stele::lodestone_host::render_guard();
    let mut view = open(source, width, band, no_bg_images)?;
    view.draw().map_err(|e| e.to_string())?;
    let preview = started.elapsed();
    settle_images(&mut view)?;
    if viewport_height.is_some() {
        if let Some(id) = fragment {
            view.document_mut().fragment(id);
        }
    }
    let height = fixed.map_or_else(
        || lodestone::projection::content_height(&view).clamp(1, MAX_PNG_HEIGHT),
        |_| window_height,
    );
    // A framebuffer width comes from sysfs and can far exceed an ordinary
    // monitor. Retain the same peak output size as the largest PNG.
    let height = height.min(DEFAULT_PNG_WIDTH * MAX_PNG_HEIGHT / width);
    let rows = if chrome { page_height } else { height };
    let result = capture(&mut view, width, height, top as u32, rows)?;
    if stats {
        let paint = started.elapsed();
        let bytes = view.document_mut().sample_memory();
        // Count document text once, independently of overlapping capture bands.
        stele::text::translit::reset_missing_glyph_count();
        for run in lodestone::projection::text_runs(&view)? {
            let _ = stele::text::translit::resolve(&run.text);
        }
        eprintln!(
            "lodestone page=1 preview_us={} paint_us={} cache_bytes={bytes}",
            preview.as_micros(),
            paint.as_micros()
        );
    }
    Ok(result)
}

// Only framebuffer and browser chrome need a random-access surface.
fn capture_surface(
    view: &mut View<'_>,
    width: u32,
    height: u32,
    top: u32,
    rows: u32,
    chrome: bool,
) -> Result<MemSurface, String> {
    let mut surface = MemSurface::new(width, height, Color::WHITE);
    paint_bands(view, width, rows, false, |y, row| {
        surface.write_xrgb_row(top + y, row);
        Ok(())
    })?;
    if chrome {
        let layout = chrome::layout(width, height);
        chrome::draw(
            &mut surface,
            &layout,
            &chrome::ChromeState {
                url: view.document().base(),
                edit: None,
                status: "Done",
                loading: false,
                throbber_frame: 0,
                can_go_back: false,
                can_go_forward: false,
            },
        );
    }
    Ok(surface)
}

/// Match png 0.17's deterministic RGBA8/Sub/Fast row schedule. Retain only
/// one filtered line and the compressed stream, never a page-sized RGBA copy.
/// The image decoder already links the same fdeflate crate.
fn encode_document(
    view: &mut View<'_>,
    width: u32,
    height: u32,
    path: &str,
    fixed_viewport: bool,
) -> Result<(), String> {
    let mut compressor = fdeflate::Compressor::new(Vec::new()).map_err(|e| e.to_string())?;
    let mut line = vec![0u8; 1 + width as usize * 4];
    line[0] = png::FilterType::Sub as u8;
    paint_bands(view, width, height, fixed_viewport, |_, row| {
        // Opaque Sub rows are zero except at color transitions. On a 486
        // one word compare beats four channel subtractions on plain paper.
        line[1..].fill(0);
        line[4] = 255;
        let mut left = 0;
        for (dst, &pixel) in line[1..].chunks_exact_mut(4).zip(row) {
            if pixel != left {
                let [_, r, g, b] = pixel.to_be_bytes();
                let [_, lr, lg, lb] = left.to_be_bytes();
                dst[0] = r.wrapping_sub(lr);
                dst[1] = g.wrapping_sub(lg);
                dst[2] = b.wrapping_sub(lb);
                left = pixel;
            }
        }
        compressor.write_data(&line).map_err(|e| e.to_string())
    })?;
    let data = compressor.finish().map_err(|e| e.to_string())?;
    // Do not duplicate the compressed page just to add its PNG framing.
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_chunk(png::chunk::IDAT, &data).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())
}

// Scrolling exposes new fixed-size images that did not affect layout.
// Drain their requests before copying pixels from each newly visible band.
fn settle_images(view: &mut View<'_>) -> Result<(), String> {
    // Damage spans describe only the latest paint. Composite each image
    // before the next paint replaces the spans, otherwise earlier decoded
    // images keep their preview placeholders in the capture.
    while view.document_mut().load_next_image().map_err(|e| e.to_string())? {
        view.draw().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The final scroll position is clamped to the document's bottom. In that
/// band skip the rows that overlap the previous one rather than duplicating
/// the bottom of the document.
fn paint_bands(
    view: &mut View<'_>,
    width: u32,
    rows: u32,
    pad_with_paper: bool,
    mut emit: impl FnMut(u32, &[u32]) -> Result<(), String>,
) -> Result<(), String> {
    let width = width as usize;
    let (x, start) = view.document().offset();
    lodestone::projection::capture_origin(view, start);
    let mut copied = 0;
    while copied < rows {
        let target = start.saturating_add(copied as i32);
        view.document_mut().scroll_to(x, target);
        if copied > 0 || start != 0 {
            view.draw().map_err(|e| e.to_string())?;
            settle_images(view)?;
        }
        let skip = (target - view.document().offset().1) as usize;
        // The preview and every subsequent scroll or decode have already
        // published the completed frame, including any control overlays.
        let canvas = view.canvas();
        let before = copied;
        for row in canvas
            .pixels()
            .chunks_exact(width)
            .skip(skip)
            .take((rows - copied) as usize)
        {
            emit(copied, row)?;
            copied += 1;
        }
        if before == copied {
            break;
        }
    }
    if copied != rows {
        if !pad_with_paper {
            return Err("page ended before the last capture band".into());
        }
        // A fixed viewport can extend past the last scrollable band. Stream
        // the white paper that the old prefilled surface left untouched.
        let paper = vec![0xffffff; width];
        for y in copied..rows {
            emit(y, &paper)?;
        }
    }
    Ok(())
}

/// Audit the resolved colors emitted by the same layout as the capture.
/// A transparent run over an image has no single background to compare.
pub(super) fn audit_contrast(source: &str) -> Result<Vec<String>, String> {
    use stele::style::contrast::{contrast_ratio, CONTRAST_MIN};
    let _guard = stele::lodestone_host::render_guard();
    let mut view = open_opts(source, DEFAULT_PNG_WIDTH, CHROME_WINDOW_HEIGHT, false)?;
    view.document_mut().render().map_err(|e| e.to_string())?;
    let mut failures = Vec::new();
    for run in stele::lodestone_host::text_runs(&view)? {
        let Some(bg) = run.background else { continue };
        if run.text.trim().is_empty() {
            continue;
        }
        let ratio = contrast_ratio(rgb(run.foreground), rgb(bg));
        if ratio < CONTRAST_MIN {
            let snippet: String = run.text.chars().take(60).collect();
            failures.push(format!(
                "contrast violation: {ratio:.2}:1 (< {CONTRAST_MIN:.1}:1) at ({},{}) text={snippet:?}",
                run.x, run.y,
            ));
        }
    }
    Ok(failures)
}

fn rgb(pixel: u32) -> Color {
    let [_, r, g, b] = pixel.to_be_bytes();
    Color::rgb(r, g, b)
}
