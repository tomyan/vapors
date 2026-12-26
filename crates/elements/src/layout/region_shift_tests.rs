//! A row region's root that moves keeps its paint (`kept_region_shift.rs`,
//! E663): when the root and every member snap to the device grid moved by
//! the same whole delta, the root's part, which holds its members' quads,
//! texts and hits, is shifted and not painted again; any other move
//! paints it again. Each update's kept paint is compared with a new
//! paint by the debug check (`kept_paint_check.rs`), and each page with
//! the same page with regions off: items, positions and the hit at each
//! pixel centre.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::element;
use crate::layout::region::build::production_selection;
use crate::layout::region::parity::assert_as_off;
use crate::update::Viewport;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "a moved region root's part is shifted when its root and every member snap by one whole delta \
    (kept_region_shift.rs, kept_shift.rs), else painted again; reproduce: cargo nextest run -p vapors-elements \
    layout::region::shift_tests";

/// A spacer over three rows in the row program's form, 16 px high so each
/// starts on a whole device pixel at every scale here; each label has a
/// background and takes the pointer; the rows start off whole pixels
/// across (`margin-left`) so members' edges are fractions at each scale.
const CSS: &str = "body { margin: 0 } .spacer { height: 20px } \
    .row { display: flex; align-items: center; height: 16px; gap: 3px; margin-left: 2.3px } \
    .label { background-color: #246; font-size: 11px }";

const ROWS: usize = 3;

/// The page, regions off or on: its spacer.
fn page(regions_off: bool) -> (Document, NodeId) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.boxes.regions_off = regions_off;
    let body = doc.body();
    let spacer = element(&mut doc, body, "spacer", None);
    for _ in 0..ROWS {
        let row = element(&mut doc, body, "row", None);
        let hint = doc.arena.get_mut(row, "hint").element_mut();
        hint.expect("an element").region_hint = true;
        element(&mut doc, row, "label", Some("alpha"));
        element(&mut doc, row, "label", Some("be"));
    }
    doc.add_stylesheet("page.css", CSS).expect("parses");
    (doc, spacer)
}

/// Both pages updated at `scale`, then again with the spacer `height`
/// px high: regions off, regions on.
fn moved(scale: f32, height: &str) -> (Document, Document) {
    let viewport = Viewport {
        width: 300.0,
        height: 200.0,
        scale,
    };
    let pages = [true, false].map(|off| {
        let (mut doc, spacer) = page(off);
        doc.update(viewport).expect("updates");
        doc.set_attribute(spacer, "style", &format!("height: {height}px"));
        doc.update(viewport).expect("updates");
        doc
    });
    let [off, on] = pages;
    (off, on)
}

#[test]
fn rows_moved_by_whole_device_pixels_are_shifted_at_each_scale() {
    for (scale, height) in [(1.0, "31"), (1.25, "24"), (1.5, "22"), (2.0, "20.5")] {
        // Given / When: the rows move down a whole number of device pixels
        let _production = production_selection();
        let (off, on) = moved(scale, height);

        // Then: each root's part is shifted and no row painted, where
        // with regions off each row's five boxes are shifted or, those
        // off whole pixels down the page, painted again
        let (off_counts, on_counts) = (off.update_counts(), on.update_counts());
        assert_eq!(
            on.boxes.regions.records().count(),
            ROWS,
            "scale {scale}; {FIX}"
        );
        assert_eq!(on_counts.boxes_shifted, ROWS, "scale {scale}; {FIX}");
        assert_eq!(
            on_counts.boxes_painted + ROWS * 5,
            off_counts.boxes_painted + off_counts.boxes_shifted,
            "scale {scale}; {FIX}"
        );
        assert_as_off(&off, &on, FIX);
    }
}

#[test]
fn rows_moved_off_the_device_grid_are_painted_again() {
    for (scale, height) in [(1.0, "20.5"), (1.25, "21"), (1.5, "21")] {
        // Given / When: the rows move down a fraction of a device pixel
        let _production = production_selection();
        let (off, on) = moved(scale, height);

        // Then
        let (off_counts, on_counts) = (off.update_counts(), on.update_counts());
        assert_eq!(off_counts.boxes_shifted, 0, "scale {scale}; {FIX}");
        assert_eq!(on_counts.boxes_shifted, 0, "scale {scale}; {FIX}");
        assert_eq!(
            on_counts.boxes_painted + ROWS * 4,
            off_counts.boxes_painted,
            "scale {scale}; {FIX}"
        );
        assert_as_off(&off, &on, FIX);
    }
}
