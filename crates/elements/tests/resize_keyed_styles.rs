//! A resize over keyed elements (docs/plans/resize-keeps-styles.md):
//! bound lengths are px and read no viewport, so they are kept; a `vw`
//! length in a compiled sheet is a read whichever element of the key
//! computed the shared style, and elements that only took the shared
//! style follow the width with it.

use std::cell::RefCell;
use std::rc::Rc;

use crate::support;

use support::document;
use support::oracle::assert_matches_full;
use support::resize_page::at;
use vapors_dom::{BoundProperty, BoundValue, CompiledSheet, Dom, NodeId, StyleKey};
use vapors_elements::{Document, UpdateCounts, Viewport};

const SCOPE: &str = "resize_bars.wisp";
const STRIP: &str = ".strip { display: flex; align-items: flex-end; height: 100px; }";

static BAR: StyleKey = StyleKey {
    site: "crates/x/resize_bars.wisp:3:5",
    scope: Some(SCOPE),
    tag: "div",
    classes: &["bar"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[BoundProperty::Height],
    winners: vapors_dom::Winners::Unanalysed,
};

struct Bars {
    doc: Rc<RefCell<Document>>,
    strip: NodeId,
    nodes: Vec<NodeId>,
}

/// A strip of four bars under `bar_css`, each bound to a 10 px height,
/// updated once at 400 by 300.
fn bars(bar_css: &str) -> Bars {
    let mut doc = document();
    doc.add_style(CompiledSheet::for_tests(
        SCOPE,
        &format!("{bar_css} {STRIP}"),
    ));
    let strip = doc.create_element("div");
    doc.set_attribute(strip, "class", "strip");
    doc.set_attribute(strip, "data-wisp", SCOPE);
    doc.append(doc.body(), strip);
    let nodes = (0..4).map(|_| bar(&mut doc, strip)).collect();
    doc.update(at(400.0, 300.0)).expect("updates");
    Bars {
        doc: Rc::new(RefCell::new(doc)),
        strip,
        nodes,
    }
}

fn bar(doc: &mut Document, strip: NodeId) -> NodeId {
    let bar = doc.create_keyed_element(&BAR);
    doc.bind_style(bar, BoundProperty::Height, BoundValue::Length(10.0));
    doc.append(strip, bar);
    bar
}

impl Bars {
    fn update(&self, viewport: Viewport) -> UpdateCounts {
        let mut doc = self.doc.borrow_mut();
        doc.update(viewport).expect("updates");
        doc.update_counts()
    }

    /// The border box size of bar `nth`.
    fn size(&self, nth: usize) -> [f32; 2] {
        let doc = self.doc.borrow();
        let painted = doc.painted().expect("updated");
        let found = painted.border_box(self.nodes[nth]).expect("laid out");
        [found.width, found.height]
    }
}

#[test]
fn bound_px_heights_are_kept_across_a_size_change() {
    // Given
    let bars = bars(".bar { width: 2px; height: 5px; }");

    // When
    let counts = bars.update(at(600.0, 200.0));

    // Then
    assert_eq!(
        (counts.elements_restyled, counts.boxes_built),
        (0, 0),
        "{counts:#?}"
    );
    assert_eq!(bars.size(3), [2.0, 10.0]);
    assert_matches_full(&bars.doc, at(600.0, 200.0), "wider and shorter");
}

#[test]
fn a_bound_height_set_with_a_size_change_restyles_that_bar_only() {
    // Given
    let bars = bars(".bar { width: 2px; height: 5px; }");

    // When
    let (bar, height) = (bars.nodes[1], BoundValue::Length(60.0));
    bars.doc
        .borrow_mut()
        .bind_style(bar, BoundProperty::Height, height);
    let counts = bars.update(at(600.0, 200.0));

    // Then
    assert_eq!(counts.elements_restyled, 1, "{counts:#?}");
    assert_eq!(bars.size(1), [2.0, 60.0]);
    assert_matches_full(&bars.doc, at(600.0, 200.0), "wider with a taller bar");
}

#[test]
fn a_vw_width_in_a_compiled_sheet_follows_the_width_on_every_bar() {
    // Given: one style computed, shared by the four bars
    let bars = bars(".bar { flex: none; width: 10vw; height: 5px; }");
    assert_eq!(bars.size(3), [40.0, 10.0]);

    // When
    bars.update(at(600.0, 300.0));

    // Then
    for nth in 0..4 {
        assert_eq!(bars.size(nth), [60.0, 10.0], "bar {nth}");
    }
    assert_matches_full(&bars.doc, at(600.0, 300.0), "wider");
}

#[test]
fn a_bar_that_only_took_the_shared_vw_style_follows_the_width() {
    // Given: a bar added later; its restyle takes the shared style. A
    // release build computes nothing for it and reads no viewport; a
    // debug build computes it again to check the share, and reads it.
    let mut bars = bars(".bar { flex: none; width: 10vw; height: 5px; }");
    let added = bar(&mut bars.doc.borrow_mut(), bars.strip);
    bars.nodes.push(added);
    let taken = bars.update(at(400.0, 300.0));
    assert_eq!(taken.styles_computed, 0, "{taken:#?}");

    // When
    bars.update(at(600.0, 300.0));

    // Then
    assert_eq!(bars.size(4), [60.0, 10.0]);
    assert_matches_full(&bars.doc, at(600.0, 300.0), "wider");
}
