//! Borders, radii, shadows and the cursor: what the scene holds for an
//! element, and what is refused.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use support::{document, element, refusals, viewport};
use vapors_elements::{Cursor, Document, Viewport};
use vapors_scene::Item;

fn painted_items(sheet: &str, scale: f32) -> Vec<Item> {
    let mut doc = document();
    let body = doc.body();
    element(&mut doc, body, "div", "box");
    doc.add_stylesheet("app.css", sheet).expect("parses");
    let viewport = Viewport {
        width: 200.0,
        height: 100.0,
        scale,
    };
    doc.update(viewport)
        .expect("updates")
        .scene()
        .to_scene()
        .items()
        .to_vec()
}

#[test]
fn a_border_is_drawn_inside_the_box_with_widths_snapped_to_device_pixels() {
    // Given: 0.5px (under a device pixel at 1x: one pixel) and 2.7px (floored to 2)
    let sheet = "body { margin: 0; } .box { width: 10px; height: 10px; border-top: 0.5px solid red; border-left: 2.7px solid blue; }";

    // When
    let items = painted_items(sheet, 1.0);

    // Then: the border box is 12.0 wide, 11 tall
    let [Item::Quad(quad)] = items.as_slice() else {
        panic!("one quad: {items:?}")
    };
    assert_eq!(quad.border, [1.0, 0.0, 0.0, 2.0]);
    assert_eq!((quad.rect.width(), quad.rect.height()), (12.0, 11.0));
}

#[test]
fn at_2x_a_half_pixel_border_is_one_device_pixel() {
    // Given
    let sheet = "body { margin: 0; } .box { width: 10px; height: 10px; border: 0.5px solid red; }";

    // When
    let items = painted_items(sheet, 2.0);

    // Then
    let [Item::Quad(quad)] = items.as_slice() else {
        panic!("one quad: {items:?}")
    };
    assert_eq!(quad.border, [1.0; 4]);
}

#[test]
fn shadows_come_before_the_box_with_the_first_declared_drawn_last() {
    // Given
    let sheet = "body { margin: 0; } .box { width: 10px; height: 10px; background-color: white; border-radius: 4px; box-shadow: 0 2px 4px red, 1px 1px 0 2px blue; }";

    // When
    let items = painted_items(sheet, 1.0);

    // Then
    let [Item::Shadow(blue), Item::Shadow(red), Item::Quad(_)] = items.as_slice() else {
        panic!("{items:?}")
    };
    assert_eq!(red.blur, 4.0);
    assert_eq!((red.rect.top, red.radii[0]), (2.0, 4.0));
    assert_eq!(
        (blue.rect.left, blue.rect.right),
        (-1.0, 13.0),
        "offset 1, spread 2"
    );
    assert_eq!(blue.radii[0], 6.0, "radii grow with the spread");
}

#[test]
fn unsupported_borders_corners_and_shadows_are_refused() {
    for (sheet, expected) in [
        (
            ".box { border: 1px dashed red; }",
            "`border-top-style: dashed`",
        ),
        (".box { border-radius: 50%; }", "is a percentage"),
        (".box { box-shadow: inset 0 0 2px red; }", "inset shadow"),
    ] {
        // Given
        let mut doc = document();
        let body = doc.body();
        element(&mut doc, body, "div", "box");
        doc.add_stylesheet("app.css", sheet).expect("parses");

        // When
        let errors = refusals(&mut doc);

        // Then
        assert!(
            errors.iter().any(|e| e.contains(expected)),
            "{sheet}: {errors:?}"
        );
    }
}

#[test]
fn the_cursor_is_the_hovered_elements_and_the_arrow_elsewhere() {
    // Given
    let mut doc = document();
    let body = doc.body();
    element(&mut doc, body, "div", "box");
    doc.add_stylesheet(
        "app.css",
        "body { margin: 0; } .box { height: 10px; cursor: pointer; }",
    )
    .expect("parses");
    doc.update(viewport(100.0, 100.0)).expect("updates");
    let doc = Rc::new(RefCell::new(doc));

    // When
    let (over, outside) = (
        doc.borrow().cursor([5.0, 5.0]),
        doc.borrow().cursor([5.0, 50.0]),
    );

    // Then
    assert_eq!((over, outside), (Cursor::Pointer, Cursor::Default));
    let _ = Document::hit;
}

#[test]
fn a_rounded_corner_where_borders_of_two_widths_meet_is_refused_naming_it() {
    // Given: the top-left corner is rounded and its borders are 2 and 4 px
    let mut doc = document();
    let body = doc.body();
    element(&mut doc, body, "div", "box");
    doc.add_stylesheet("app.css", ".box { border-top: 2px solid red; border-left: 4px solid red; border-top-left-radius: 8px; }")
        .expect("parses");

    // When
    let errors = refusals(&mut doc);

    // Then
    assert_eq!(errors.len(), 1, "{errors:?}");
    let error = &errors[0];
    assert!(
        error.starts_with("app.css:1:63: <div class=\"box\">: `border-top-left-radius: 8px`"),
        "{error}"
    );
    assert!(error.contains("elliptical inner corner"), "{error}");
}

#[test]
fn equal_borders_at_a_rounded_corner_and_unequal_ones_at_a_square_corner_are_drawn() {
    // Given: rounded top-left with equal widths; square bottom-right with 1 and 5
    let sheet = "body { margin: 0; } .box { width: 10px; height: 10px; border-top: 2px solid red; border-left: 2px solid red; border-bottom: 1px solid red; border-right: 5px solid red; border-top-left-radius: 6px; }";

    // When
    let items = painted_items(sheet, 1.0);

    // Then
    assert_eq!(items.len(), 1, "{items:?}");
}

#[test]
fn a_negative_shadow_blur_is_refused() {
    // Given
    let mut doc = document();
    let body = doc.body();
    element(&mut doc, body, "div", "box");
    doc.add_stylesheet("app.css", ".box { box-shadow: 0 2px -4px red; }")
        .expect("parses");

    // When
    let errors = refusals(&mut doc);

    // Then
    assert!(
        errors
            .iter()
            .any(|e| e.contains("negative blur radius") && e.starts_with("app.css:1:")),
        "{errors:?}"
    );
}

#[test]
fn a_border_radius_past_chromiums_largest_length_is_drawn_at_it() {
    // Given: a box larger than twice the largest radius, so its radii are
    // not fitted down, with a radius past f32's range (which parsed to
    // infinity) and one just past the largest
    for radius in ["1e39px", "33554431px"] {
        let sheet = format!(
            "body {{ margin: 0; }} .box {{ width: 70000000px; height: 70000000px; \
             background-color: red; border-radius: {radius}; }}"
        );

        // When
        let items = painted_items(&sheet, 1.0);

        // Then: 33,554,428px, as Chromium 157 computes it
        let [Item::Quad(quad)] = items.as_slice() else {
            panic!("{radius}: one quad, got {items:?}");
        };
        assert_eq!(quad.radii, [33_554_428.0; 4], "{radius}");
    }
}

#[test]
fn an_infinite_radius_times_a_font_size_of_0_is_square_as_in_chromium() {
    // Given: `1e999em` at font-size 0, which Chromium 157 computes as 0px
    // (it clamps the literal to f32's largest, and that times 0 is 0)
    let sheet = "body { margin: 0; } .box { width: 100px; height: 60px; \
        background-color: red; font-size: 0; border-radius: 1e999em; }";

    // When
    let items = painted_items(sheet, 1.0);

    // Then: drawn with square corners, not refused
    let [Item::Quad(quad)] = items.as_slice() else {
        panic!("one quad, got {items:?}");
    };
    assert_eq!(quad.radii, [0.0; 4]);
}

#[test]
fn an_infinite_vw_radius_in_a_window_resized_to_nothing_updates_as_in_chromium() {
    // Given: a `1e999vw` radius, laid out in a window
    let mut doc = document();
    let body = doc.body();
    element(&mut doc, body, "div", "box");
    let sheet = "body { margin: 0; } .box { width: 100px; height: 60px; \
        background-color: red; border-radius: 1e999vw; }";
    doc.add_stylesheet("app.css", sheet).expect("parses");
    let at = |width, height| Viewport {
        width,
        height,
        scale: 1.0,
    };
    doc.update(at(400.0, 300.0)).expect("updates");

    // When: the window is resized to nothing, where the radius is an
    // infinite length times 0
    let resized = doc.update(at(0.0, 0.0)).map(quad_radii);

    // Then: it updates, with square corners (Chromium computes the radius
    // as 0px), and back at a size the box is a pill again
    assert_eq!(
        resized,
        Ok(vec![[0.0; 4]]),
        "a resize to 0x0 is not refused"
    );
    let painted = doc.update(at(400.0, 300.0)).expect("updates");
    assert_eq!(quad_radii(painted), vec![[30.0; 4]], "a pill at 400x300");
}

/// The radii of every quad `painted` draws.
fn quad_radii(painted: &vapors_elements::Painted) -> Vec<[f32; 4]> {
    let scene = painted.scene().to_scene();
    let quads = scene.items().iter().filter_map(|item| match item {
        Item::Quad(quad) => Some(quad.radii),
        _ => None,
    });
    quads.collect()
}
