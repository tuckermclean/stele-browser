//! Render the same content viewport as the interactive window, including controls.
use super::{CHROME_WINDOW_HEIGHT, DEFAULT_PNG_WIDTH};
use std::time::Instant;
use stele::{
    backend::{chrome, raster},
    surface::{Color, MemSurface, Surface},
};

pub(super) fn write_lodestone_png(
    source: &str,
    path: &str,
    chrome: bool,
    viewport_height: Option<u32>,
    fragment: Option<&str>,
    stats: bool,
) -> Result<(), String> {
    let started = Instant::now();
    let width = DEFAULT_PNG_WIDTH;
    let height = viewport_height.unwrap_or(CHROME_WINDOW_HEIGHT);
    let layout = chrome::layout(width, height);
    let (page_height, top) = if chrome {
        (layout.viewport.h, layout.viewport.y)
    } else {
        (height, 0)
    };
    let mut view = stele::lodestone_host::open(source, width, page_height)?;
    view.draw().map_err(|e| e.to_string())?;
    let preview = started.elapsed();
    view.finish_loading().map_err(|e| e.to_string())?;
    if let Some(id) = fragment {
        view.document_mut().fragment(id);
    }
    let canvas = view.draw().map_err(|e| e.to_string())?;
    let mut surface = MemSurface::new(width, height, Color::WHITE);
    for (y, row) in canvas.pixels().chunks_exact(width as usize).enumerate() {
        for (x, pixel) in row.iter().enumerate() {
            let [_, r, g, b] = pixel.to_be_bytes();
            surface.put_pixel(x as i32, top + y as i32, Color::rgba(r, g, b, 255));
        }
    }
    if chrome {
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
    if stats {
        let paint = started.elapsed();
        let bytes = view.document_mut().sample_memory();
        eprintln!(
            "lodestone page=1 preview_us={} paint_us={} cache_bytes={bytes}",
            preview.as_micros(),
            paint.as_micros()
        );
    }
    std::fs::write(path, raster::encode_png(&surface)).map_err(|e| e.to_string())
}
