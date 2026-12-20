//! The largest an svg icon is drawn (docs/icons.md, The subset): an
//! svg whose width or height times the viewport scale is over 256
//! device px is refused before layout, naming the element, both sizes
//! and the fix.

use crate::support;

use support::svg_page::{PATH, SVG, assert_accepted, assert_refused, icon, with_attributes};
use support::{element, refusals_at, viewport};
use vapors_dom::{Dom, NodeId};
use vapors_elements::{Document, Viewport};

fn scaled(scale: f32) -> Viewport {
    Viewport {
        scale,
        ..viewport(400.0, 300.0)
    }
}

#[test]
fn an_svg_over_256_device_px_is_refused_naming_both_sizes_and_the_fix() {
    // Given: 130 CSS px at 2x is 260 device px
    let (mut doc, _) = icon("", &[("width", "130"), ("height", "130")], &[]);

    // When
    let errors = refusals_at(&mut doc, scaled(2.0));

    // Then
    let says = [
        "<svg class=\"icon\">",
        "130 x 130 CSS px",
        "260 x 260 device px",
        "256 px",
        "draw it smaller, or as an image",
    ];
    assert!(
        errors.iter().any(|e| says.iter().all(|s| e.contains(s))),
        "{says:?} in {errors:#?}"
    );
}

#[test]
fn an_svg_of_exactly_256_device_px_is_accepted() {
    // Given
    let (mut doc, _) = icon("", &[("width", "128"), ("height", "128")], &[]);

    // When
    let updated = doc.update(scaled(2.0));

    // Then
    assert!(updated.is_ok(), "{:?}", updated.err());
}

#[test]
fn touches_icons_are_accepted() {
    for (size, scale) in [("16", 1.0), ("16", 3.0), ("48", 3.0)] {
        // Given
        let viewbox = format!("0 0 {size} {size}");
        let attributes = [("width", size), ("height", size), ("viewBox", &viewbox)];
        let (mut doc, _) = icon("", &attributes, &[]);

        // When
        let updated = doc.update(scaled(scale));

        // Then
        assert!(updated.is_ok(), "{size} at {scale}x: {:?}", updated.err());
    }
}

#[test]
fn a_scale_change_that_lifts_an_accepted_svg_over_the_limit_is_refused_on_the_next_update() {
    // Given: 100 CSS px is 100 device px at 1x, accepted
    let (mut doc, _) = icon(
        "",
        &[
            ("width", "100"),
            ("height", "100"),
            ("viewBox", "0 0 100 100"),
        ],
        &[],
    );
    doc.update(scaled(1.0)).expect("accepted at 1x");

    // When: the viewport moves to 3x, 300 device px
    let errors = refusals_at(&mut doc, scaled(3.0));

    // Then
    assert!(
        errors.iter().any(|e| e.contains("300 x 300 device px")),
        "{errors:#?}"
    );
}

#[test]
fn a_wide_svg_is_refused_on_its_longer_side() {
    // Given: 300 x 10 at 1x
    let (mut doc, _) = icon(
        "",
        &[("width", "300"), ("height", "10"), ("viewBox", "0 0 30 1")],
        &[],
    );

    // When / Then
    assert_refused(&mut doc, &["300 x 10 CSS px", "draw it smaller"]);
}

/// A 300 px svg whose one path is filled, so drawn as shapes and not held
/// to the limit, updated once; and the path.
fn large_and_filled() -> (Document, NodeId) {
    let (mut doc, svg) = icon(
        "",
        &[("width", "300"), ("height", "300")],
        &[("fill", "red")],
    );
    assert_accepted(&mut doc);
    let path = doc.children(svg)[0];
    (doc, path)
}

#[test]
fn a_shown_svg_over_the_limit_is_refused_once_its_path_alone_is_no_longer_filled() {
    // Given
    let (mut doc, path) = large_and_filled();

    // When: only the path changes, which makes the svg an icon
    doc.set_attribute(path, "fill", "none");

    // Then
    assert_refused(&mut doc, &["300 x 300 CSS px", "256 px"]);
}

#[test]
fn an_svg_refused_once_its_path_was_not_filled_is_accepted_once_it_is_filled_again() {
    // Given: refused
    let (mut doc, path) = large_and_filled();
    doc.set_attribute(path, "fill", "none");
    assert_refused(&mut doc, &["256 px"]);

    // When: only the path changes
    doc.set_attribute(path, "fill", "red");

    // Then
    assert_accepted(&mut doc);
}

#[test]
fn a_shown_svg_over_the_limit_is_refused_once_its_filled_path_is_taken_out_or_moved_to_another() {
    for moved in [false, true] {
        // Given: a filled path and a stroked one, and an icon of 16 px
        let (mut doc, filled) = large_and_filled();
        let svg = doc.parent(filled).expect("in the svg");
        let body = doc.body();
        let other = element(&mut doc, body, "svg", "icon");
        with_attributes(&mut doc, other, SVG);
        for parent in [svg, other] {
            let stroked = element(&mut doc, parent, "path", "");
            with_attributes(&mut doc, stroked, PATH);
        }
        assert_accepted(&mut doc);

        // When
        if moved {
            doc.insert_before(other, filled, None);
        } else {
            doc.remove(filled);
        }

        // Then
        assert_refused(&mut doc, &["300 x 300 CSS px", "256 px"]);
    }
}

#[test]
fn an_svg_is_checked_once_however_many_of_its_paths_change_with_it_or_without() {
    // Given: a path that inherits its svg's colour
    let (mut doc, svg) = icon("} .icon.blue { color: blue", &[], &[]);
    assert_accepted(&mut doc);
    let path = doc.children(svg)[0];

    // When: only the path changes; Then: it and its svg are checked
    doc.set_attribute(path, "stroke-width", "2");
    assert_accepted(&mut doc);
    assert_eq!(doc.update_counts().elements_visited, 2);

    // When: two of its paths change; Then: they and it are checked
    let second = element(&mut doc, svg, "path", "");
    with_attributes(&mut doc, second, PATH);
    assert_accepted(&mut doc);
    doc.set_attribute(path, "stroke-width", "1");
    doc.set_attribute(second, "stroke-width", "1");
    assert_accepted(&mut doc);
    assert_eq!(doc.update_counts().elements_visited, 3);

    // When: all are restyled; Then: each is checked once
    doc.set_attribute(svg, "class", "icon blue");
    assert_accepted(&mut doc);
    assert_eq!(doc.update_counts().elements_restyled, 3);
    assert_eq!(doc.update_counts().elements_visited, 3);
}
