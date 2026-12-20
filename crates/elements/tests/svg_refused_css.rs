//! CSS vapors refuses on a shape of an svg (`svg_route.rs`): the update is
//! refused with the diagnostic any element gets, and with no other, as
//! which route draws an svg may not be known until the shape has a style.
//! Once the CSS is taken away the svg is checked, laid out and painted as
//! in a document that never had it.

use std::cell::RefCell;
use std::rc::Rc;

use crate::support;

use support::oracle::{assert_matches_full, snapshot};
use support::svg_page::{
    PATH, SVG, assert_accepted, assert_refused, changed, icon, with_attributes,
};
use support::svg_shapes_page::{RECT, Shape, drawn, page};
use support::{document, element, refusals, viewport};
use vapors_dom::{Dom, NodeId};
use vapors_elements::{Document, Viewport};
use vapors_scene::Item;

/// Refuses each path while the svg has the class `faded`.
const FADED: &str = "} .icon.faded path { opacity: 0.5";

/// What each of `errors` says after its element, a `<tag>`.
fn after_element(errors: &[String], tag: &str) -> Vec<String> {
    let after = |error: &String| {
        let (element, why) = error.split_once(">: ")?;
        element.contains(&format!("<{tag}")).then(|| why.to_owned())
    };
    (errors.iter())
        .map(|error| after(error).unwrap_or_else(|| panic!("{error} names no <{tag}>")))
        .collect()
}

/// The refusal a `div` of `opacity: 0.5` gets, after its element.
fn opacity_on_a_div() -> String {
    let mut doc = document();
    let body = doc.body();
    element(&mut doc, body, "div", "");
    doc.add_stylesheet("refused.css", "div { opacity: 0.5; }")
        .expect("parses");
    let mut on_div = after_element(&refusals(&mut doc), "div");
    assert_eq!(on_div.len(), 1, "{on_div:?}");
    assert!(on_div[0].starts_with("`opacity: 0.5`"), "{on_div:?}");
    on_div.remove(0)
}

#[test]
fn refused_css_on_a_shape_is_reported_as_on_any_element_and_alone() {
    // Given
    let on_div = opacity_on_a_div();
    let (path, rect): (Shape, Shape) = (("path", PATH), ("rect", RECT));
    for (shapes, tag, count) in [
        (&[path][..], "path", 1),
        (&[path, path], "path", 2),
        (&[path, rect], "path", 1),
        (&[rect, path], "path", 1),
        (&[path, rect], "rect", 1),
        (&[rect], "rect", 1),
    ] {
        // When
        let (mut doc, _) = page(&[shapes]);
        doc.add_stylesheet("refused.css", &format!("{tag} {{ opacity: 0.5; }}"))
            .expect("parses");
        let errors = refusals(&mut doc);

        // Then
        assert_eq!(
            after_element(&errors, tag),
            vec![on_div.clone(); count],
            "{errors:?}"
        );
    }
}

/// An icon of `size` px, its path with `path`'s changes, updated once and
/// then refused for its path's CSS alone.
fn faded(size: &str, path: &[(&str, &str)]) -> Document {
    let (mut doc, svg) = icon(FADED, &[("width", size), ("height", size)], path);
    assert_accepted(&mut doc);
    doc.set_attribute(svg, "class", "icon faded");
    let errors = refusals(&mut doc);
    assert_eq!(after_element(&errors, "path").len(), 1, "{errors:?}");
    doc
}

/// Takes `faded` off the svg and gives its path `attributes`.
fn put_right(doc: &mut Document, attributes: &[(&str, &str)]) {
    let svg = doc.children(doc.body())[0];
    doc.set_attribute(svg, "class", "icon");
    let path = doc.children(svg)[0];
    with_attributes(doc, path, attributes);
}

/// What `doc` shows at `view`, without the entry each shape names, which
/// differs between two documents that show the same.
/// `assert_matches_full` compares the entries.
fn shown(doc: &Rc<RefCell<Document>>, view: Viewport) -> String {
    let shown = format!("{:?}", snapshot(doc, view));
    let (first, rest) = shown.split_once("RuntimeRef {").unwrap_or((&shown, ""));
    let rest = rest
        .split("RuntimeRef {")
        .filter_map(|part| part.split_once('}'));
    rest.fold(first.to_owned(), |out, (_, after)| out + after)
}

#[test]
fn an_svg_whose_path_s_css_was_refused_is_shown_as_in_a_fresh_document_once_put_right() {
    let (stroked, filled) = (&[][..], &[("fill", "red")][..]);
    let moved = &[("fill", "red"), ("d", "M3 3h8v8h-8z")][..];
    for (before, after) in [
        (stroked, stroked),
        (stroked, filled),
        (filled, &[("fill", "none")][..]),
        (filled, filled),
        (filled, moved),
    ] {
        // Given
        let mut doc = faded("16", before);

        // When
        put_right(&mut doc, after);

        // Then: as a document made in that state, and as made again itself
        let case = format!("{before:?} to {after:?}");
        let view = viewport(400.0, 300.0);
        let (fresh, _) = icon(FADED, &[], &changed(before, after));
        let doc = Rc::new(RefCell::new(doc));
        let fresh = Rc::new(RefCell::new(fresh));
        assert_eq!(shown(&doc, view), shown(&fresh, view), "{case}");
        assert_matches_full(&doc, view, &case);
    }
}

#[test]
fn an_svg_over_the_icon_limit_is_held_to_it_once_its_path_s_css_is_put_right() {
    // Given: 300 px and filled, so drawn as shapes, which have no limit
    let mut doc = faded("300", &[("fill", "red")]);

    // When: the path is put right as an icon's; Then
    put_right(&mut doc, &[("fill", "none")]);
    assert_refused(&mut doc, &["300 x 300 CSS px", "256 px"]);

    // When: filled again; Then
    put_right(&mut doc, &[("fill", "red")]);
    assert_accepted(&mut doc);
}

/// An icon whose first path is refused for its CSS, and the rule of an
/// svg a test adds (a sheet added later would restyle every element).
fn first_path_refused() -> (Document, NodeId) {
    let css = "} .other { display: block; } .icon path:first-child { opacity: 0.5";
    let (mut doc, svg) = icon(css, &[], &[]);
    assert_refused(&mut doc, &["<path>", "`opacity: 0.5`"]);
    (doc, svg)
}

#[test]
fn an_svg_is_drawn_once_another_shape_ends_the_refused_css_of_its_path() {
    // Given
    let (mut doc, svg) = first_path_refused();

    // When: a rect is put before it, so it is not the first child
    let path = doc.children(svg)[0];
    let rect = doc.create_element("rect");
    with_attributes(&mut doc, rect, RECT);
    doc.insert_before(svg, rect, Some(path));

    // Then: the rect's fill, then the path's stroke
    assert_eq!(drawn(&mut doc).len(), 2);
}

#[test]
fn an_svg_is_drawn_once_its_refused_path_is_taken_out_or_moved_to_another() {
    for moved in [false, true] {
        // Given: a rect after the refused path
        let (mut doc, svg) = first_path_refused();
        let path = doc.children(svg)[0];
        let rect = element(&mut doc, svg, "rect", "");
        with_attributes(&mut doc, rect, RECT);

        // When
        if moved {
            let body = doc.body();
            let other = element(&mut doc, body, "svg", "other");
            with_attributes(&mut doc, other, SVG);
            doc.insert_before(other, path, None);
        } else {
            doc.remove(path);
        }

        // Then: the rect's fill, and the moved path as the other's icon
        assert_eq!(drawn(&mut doc).len(), 1, "moved: {moved}");
        let painted = doc.update(viewport(400.0, 300.0)).expect("updates");
        let scene = painted.scene().to_scene();
        let icons = (scene.items().iter()).filter(|item| matches!(item, Item::Icon { .. }));
        assert_eq!(icons.count(), usize::from(moved), "moved: {moved}");
    }
}

/// The refusals of an svg of 300 px, over the limit of an icon, which its
/// filled path keeps it from being, its class `icon` styled `css`.
fn large_filled_svg_refused(css: &str) -> Vec<String> {
    let sizes = [("width", "300"), ("height", "300")];
    let (mut doc, _) = icon(css, &sizes, &[("fill", "red")]);
    refusals(&mut doc)
}

#[test]
fn refused_css_on_an_svg_is_reported_alone() {
    // When
    let errors = large_filled_svg_refused("opacity: 0.5");

    // Then
    assert_eq!(after_element(&errors, "svg"), [opacity_on_a_div()]);
}

#[test]
fn refused_css_on_a_path_of_a_hidden_svg_is_reported_alone() {
    // When
    let errors = large_filled_svg_refused("display: none; } .icon path { opacity: 0.5");

    // Then
    assert_eq!(after_element(&errors, "path"), [opacity_on_a_div()]);
}
