//! A region's hit agrees with today's at member edges on fractional
//! positions, and the guard's stacking list matches what the style reader
//! honours: opacity, transform and filter are refused before any record
//! forms.

use vapors_dom::NodeId as DomNode;
use vapors_text::FontSystem;

use super::compose_tests::assert_points_composed_as_ordinary;
use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element, page};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region.rs; reproduce: cargo nextest run -p vapors-elements layout::region";

const CSS: &str = ".root { margin-left: 0.3px; margin-top: 0.45px; width: 200.7px; padding: 0.35px } \
    .a { margin-left: 3.15px; width: 10.1px; height: 7.3px } .b { width: 33.33px; height: 5.55px }";

/// Points on and one float step either side of each edge of `rect`,
/// at its middle.
fn edge_points(r: crate::layout::BoxRect) -> Vec<[f32; 2]> {
    let (mid_x, mid_y) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
    let near = |at: f32| [at.next_down(), at, at.next_up()];
    let mut points: Vec<[f32; 2]> = near(r.x)
        .into_iter()
        .chain(near(r.x + r.width))
        .map(|x| [x, mid_y])
        .collect();
    points.extend(
        near(r.y)
            .into_iter()
            .chain(near(r.y + r.height))
            .map(|y| [mid_x, y]),
    );
    points
}

#[test]
fn the_hit_agrees_with_todays_at_member_edges_on_fractional_positions() {
    // Given
    let mut built = None;
    let doc = page(CSS, |doc, body| {
        let root = element(doc, body, "root", None);
        let members = vec![element(doc, root, "a", None), element(doc, root, "b", None)];
        built = Some((root, members));
    });
    let (root, members): (DomNode, Vec<DomNode>) = built.expect("built");
    let painted = doc.painted().expect("painted");
    let origin = painted.border_box(root).expect("a box");
    assert!(
        origin.x.fract() != 0.0,
        "the root sits at a fractional x: {origin:?}; {FIX}"
    );

    // When / Then
    let points: Vec<[f32; 2]> = members
        .iter()
        .flat_map(|&node| edge_points(painted.border_box(node).expect("a box")))
        .collect();
    assert_points_composed_as_ordinary(&doc, root, &points, "fractional edges");
}

#[test]
fn opacity_transform_and_filter_are_refused_before_a_record_could_admit_them() {
    for (property, css) in [
        ("opacity", ".a { opacity: 0.5 }"),
        ("transform", ".a { transform: translateX(1px) }"),
        ("filter", ".a { filter: blur(1px) }"),
    ] {
        // Given: a member using a stacking property the guard does not
        // check; the style reader must refuse it, or the guard must
        let mut doc = Document::new(FontSystem::bundle_only());
        let body = doc.body();
        let root = element(&mut doc, body, "root", None);
        element(&mut doc, root, "a", Some("one"));
        doc.add_stylesheet("page.css", css).expect("parses");

        // When
        let updated = doc.update(VIEWPORT);

        // Then: refused, naming the property
        let refusal = format!("{:?}", updated.err().expect(css));
        assert!(
            refusal.contains(property),
            "{css} is honoured now (refusal: {refusal}): refuse it in region_guard.rs as \
             Stacking; {FIX}"
        );
    }
}
