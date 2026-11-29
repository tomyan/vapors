//! The comparison page: a fixed set of paragraphs rendered by this crate
//! and by headless Chromium from the same fonts, sizes and colours, so
//! text quality can be judged side by side and the gamma and contrast
//! parameters tuned. `docs/text.md` records the outcome.
//!
//! The page spec and HTML compile everywhere Geist does (the `geist`
//! feature: the page is Geist's, held to Chromium with the same files);
//! running Chromium, which other oracles use too, and reading PNGs are
//! native only. Both 1x and 2x are rendered: the brief's
//! requirement 1 names both displays.

#[cfg(not(target_family = "wasm"))]
mod chromium;
#[cfg(not(target_family = "wasm"))]
mod chromium_live;
#[cfg(not(target_family = "wasm"))]
mod chromium_name;
#[cfg(not(target_family = "wasm"))]
mod chromium_pin;
#[cfg(not(target_family = "wasm"))]
mod chromium_process;
#[cfg(not(target_family = "wasm"))]
mod chromium_profile;
#[cfg(not(target_family = "wasm"))]
mod chromium_tmp;
#[cfg(not(target_family = "wasm"))]
mod chromium_warm;
mod composite;
#[cfg(feature = "geist")]
mod html;
mod measure;
#[cfg(feature = "geist")]
mod page;
#[cfg(not(target_family = "wasm"))]
mod png_file;
#[cfg(feature = "geist")]
mod spec;

#[cfg(not(target_family = "wasm"))]
pub use chromium::{Chromium, ChromiumError};
#[cfg(not(target_family = "wasm"))]
pub use chromium_live::Live;
pub use composite::{GAP, compose, row_width};
#[cfg(feature = "geist")]
pub use html::{FONT_FILES, html};
pub use measure::{INK_BAND, Rgba, ink_within_band, mean_ink};
#[cfg(feature = "geist")]
pub use page::{render_labels, render_page};
#[cfg(not(target_family = "wasm"))]
pub use png_file::{read_png, write_png};
#[cfg(feature = "geist")]
pub use spec::{
    Block, MEASURED_BLOCK, PAGE_HEIGHT, PAGE_WIDTH, SCALES, SCHEMES, Scheme, block_rect, blocks,
    body_measure_rect,
};
