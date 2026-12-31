//! One subtree built and laid out by itself, with nothing kept and no
//! lane or region: what a deferred row's descendants are answered from
//! when a reader asks for one (`row_record.rs`).

use vapors_dom::NodeId;
use vapors_text::FontSystem;

use super::boxes::build;
use super::{Calcs, LayoutBox, Placed, Settling, Slots, Source, TextCache, lay_out};

/// `root`'s boxes over `source`, laid out in `size` at `scale`; box 0 is
/// the root's.
///
/// # Panics
/// When the layout fails: the styles it reads hold no `calc()`
/// (`row_bound_edges.rs` `has_calc`), which is its only failure.
pub(crate) fn lay_out_alone(
    source: &Source<'_>,
    root: NodeId,
    fonts: &mut FontSystem,
    scale: f32,
    size: (f32, f32),
) -> crate::slot_list::SlotList<LayoutBox> {
    let fresh = Placed {
        boxes: build(source, root).into(),
        slots: Slots::default(),
        lanes: super::lane_set::SharedLanes::default(),
        scanned: std::cell::Cell::default(),
    };
    let settling = Settling {
        changed: Vec::new(),
        built: Vec::new(),
        lanes: false,
    };
    let texts = (fonts, &mut TextCache::default());
    let laid = lay_out(fresh, texts, scale, size, &Calcs::default(), settling, None);
    let placed = laid.unwrap_or_else(|failed| {
        panic!(
            "a deferred row's layout failed: {}; a row holding a calc() length is not deferred \
             (row_bound_edges.rs); reproduce: cargo test -p vapors-elements row_defer",
            failed.0
        )
    });
    placed.0.boxes
}
