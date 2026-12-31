//! Text: Parley layout over the bundled Geist fonts, CPU glyph
//! rasterisation into an atlas, gamma-correct drawing through wgpu.
//!
//! GPU tests for this crate live in `tests/gpu_*.rs`, are named `gpu_*`,
//! and run in the `gpu` tier (`cargo xtask test --tier gpu`).

mod atlas;
mod atlas_config;
mod atlas_evict;
mod atlas_grow;
mod atlas_icon;
mod atlas_notdef;
mod atlas_page;
mod atlas_pins;
mod atlas_texture;
mod atlas_types;
mod baseline;
pub mod comparison;
mod draw;
mod draw_icon;
mod draw_kept;
mod draw_kept_check;
mod draw_page;
mod fit;
mod font_bundle;
mod font_register;
mod font_system;
#[cfg(all(test, feature = "geist"))]
mod font_test_names;
pub mod fonts;
#[cfg(test)]
mod gpu_atlas_texture_tests;
mod icon;
mod icon_key;
mod icon_miter;
#[cfg(test)]
mod italic_tests;
mod layout;
mod layout_ink;
mod layout_ranges;
mod layout_runs;
mod layout_types;
mod line_metrics;
mod pen;
mod pipeline;
mod pipeline_gpu;
mod quads;
mod raster;
mod raster_types;
mod shaped;
mod style;
mod text_bound;
mod text_bound_faces;
pub use text_bound::{TextBound, TextBounder};

pub use atlas::{AtlasConfig, AtlasError, AtlasGlyph, GlyphAtlas, PageKind};
pub use atlas_config::{AtlasSizeError, FIRST_PAGE};
pub use atlas_page::AtlasPage;
pub use atlas_pins::AtlasPins;
pub use baseline::{BaselineRule, baseline_rule, baseline_rule_in, editor_line_shift, line_shift};
pub use draw::RenderTarget;
pub use draw_icon::{ICON_BLEND, IconDraw};
pub use fit::{FIT_SLACK, fit_limit, fits};
pub use font_bundle::{FontBundle, FontBundleError};
pub use font_system::FontSystem;
pub use icon::{Icon, IconError, IconStroke};
pub use layout::{Align, Glyph, GlyphRun, Layout, LayoutOptions, LineInfo, PlacedGlyph};
pub use layout_ranges::Fragment;
pub use line_metrics::{baseline_below_top, content_area, content_area_in};
pub use parley;
pub use pipeline::{BlendParams, TextPipeline};
pub use quads::TextDraw;
pub use raster::{
    Coverage, GlyphRequest, Hinting, RasterError, Rasterizer, SUBPIXEL_STEPS, subpixel_of,
};
pub use shaped::Shaped;
pub use style::{Family, LineHeight, Span, Style};

/// How far a synthesised italic moves x right per pixel up: Skia's fake
/// italic (`SK_Scalar1 / 4`), so a face with no italic slants as it does
/// in Chromium. Parley reports that a run needs one; this is the amount.
pub const SYNTHETIC_SLANT: f32 = 0.25;
