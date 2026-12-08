//! Renderer backends that consume `layout::Fragment`s (brief §10: P7 tty;
//! the framebuffer path lives in `protolith::fbdev`). The tty backend is the
//! first end-to-end target: a deterministic character-grid dump, no display
//! required, cheap to golden-test.

pub mod address_edit;
pub mod chrome;
pub mod raster;
pub mod tty;
pub mod x11;
