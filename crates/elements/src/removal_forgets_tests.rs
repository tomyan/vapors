//! A removed subtree's nodes leave every kept collection that holds
//! them: the hover sites, the kept checks and the kept calcs. The
//! removal skips a collection that holds nothing (`style_checks.rs`,
//! `kept_checks.rs`, `layout/calcs.rs`); here each holds a node of the
//! subtree, so a skip that is taken when it should not be leaves an
//! entry behind.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::test_rows::viewport;

/// Hebrew, which is laid out right to left: a text node of it refuses.
const RIGHT_TO_LEFT: &str = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";

/// A group under the body holding a hover site, an element with a calc
/// width and a refusing text node, after the update that refuses it: the
/// document, the group, the site and the text node.
fn page() -> (Document, [NodeId; 3]) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet(
        "calc.css",
        ".calc { width: calc(50% + 10px); height: 10px; }",
    )
    .expect("parses");
    let body = doc.body();
    let group = doc.create_element("div");
    let site = doc.create_element("div");
    doc.hint_hover_fill(site);
    doc.append(group, site);
    let calc = doc.create_element("div");
    doc.set_attribute(calc, "class", "calc");
    doc.append(group, calc);
    doc.append(body, group);
    doc.update(viewport()).expect("updates");
    let refusing = doc.create_text(RIGHT_TO_LEFT);
    doc.append(group, refusing);
    assert!(
        doc.update(viewport()).is_err(),
        "right-to-left text is refused"
    );
    (doc, [group, site, refusing])
}

fn calcs_held(doc: &Document) -> usize {
    let kept = doc.kept.as_ref().expect("updated");
    kept.calcs.handles().len()
}

#[test]
fn a_removed_subtree_s_hover_site_refusing_node_and_calc_are_all_forgotten() {
    // Given: each collection holds a node of the group
    let (mut doc, [group, site, refusing]) = page();
    assert!(
        doc.hover_fill_sites.contains(&site),
        "the hover site is kept"
    );
    assert!(
        doc.checks.tree.contains(&refusing),
        "the refusing node is kept"
    );
    assert_eq!(calcs_held(&doc), 1, "the calc is kept");

    // When
    doc.remove(group);

    // Then
    assert!(
        doc.hover_fill_sites.is_empty(),
        "the removed hover site is still kept"
    );
    assert!(
        doc.checks.tree.is_empty(),
        "the removed refusing node is still kept"
    );
    assert_eq!(
        calcs_held(&doc),
        0,
        "the removed element's calc is still kept"
    );
    doc.update(viewport())
        .expect("the refusing node left with the group");
}

/// The page's hover site with an entry forged in each collection that a
/// plain page leaves empty: a scene anchor's used style, a refusal, an
/// svg on the shapes route, a shape tick, and a shape it paints.
fn forge_entries(doc: &mut Document, site: NodeId) -> vapors_scene::RuntimeRef {
    let scene = crate::style::SceneUsed {
        colour: vapors_scene::Color::from_rgba8(1, 2, 3, 255),
        opacity: 1.0,
        visible: true,
        takes_pointer: true,
        cursor: crate::style::Cursor::Default,
    };
    let kept = doc.kept.as_mut().expect("updated");
    kept.scene.insert(site, scene);
    kept.refused.insert(site, Vec::new());
    let path = vapors_shapes::IconPath::parse("M0 0L4 0L0 4z").expect("parses");
    let fill = vapors_shapes::Paint::Fill(vapors_shapes::FillRule::NonZero);
    let mut shapes = doc.shapes.borrow_mut();
    shapes.svgs.insert(site, None);
    shapes.ticks.insert(site);
    let painted = shapes
        .use_for(site, &[("test", &path, fill, 1.0)])
        .expect("acquired");
    painted[0]
}

#[test]
fn a_removed_node_s_scene_style_refusal_and_shapes_are_all_forgotten() {
    // Given: every collection the removal may skip holds the site
    let (mut doc, [group, site, _]) = page();
    let shape = forge_entries(&mut doc, site);
    assert!(
        doc.shapes.borrow().get(shape).is_some(),
        "the shape is live"
    );

    // When
    doc.remove(group);

    // Then
    let kept = doc.kept.as_ref().expect("updated");
    assert!(
        !kept.scene.contains_key(&site),
        "its scene style is still kept"
    );
    assert!(
        !kept.refused.contains_key(&site),
        "its refusal is still kept"
    );
    let shapes = doc.shapes.borrow();
    assert!(!shapes.svgs.contains_key(&site), "its svg is still kept");
    assert!(
        !shapes.ticks.contains(&site),
        "its shape tick is still kept"
    );
    assert!(
        shapes.get(shape).is_none(),
        "the shape it painted is still live"
    );
}

#[test]
fn a_node_that_stays_keeps_its_entries_when_another_is_removed() {
    // Given: the site holds an entry in every collection, and a second group is added
    let (mut doc, [_, site, refusing]) = page();
    let shape = forge_entries(&mut doc, site);
    let other = doc.create_element("div");
    let body = doc.body();
    doc.append(body, other);

    // When: the other group and the refusing text are removed, not the site
    doc.remove(other);
    doc.remove(refusing);

    // Then
    let kept = doc.kept.as_ref().expect("updated");
    assert!(kept.scene.contains_key(&site) && kept.refused.contains_key(&site));
    let shapes = doc.shapes.borrow();
    assert!(shapes.svgs.contains_key(&site) && shapes.ticks.contains(&site));
    assert!(
        shapes.get(shape).is_some(),
        "the shape of a node that stays is live"
    );
    assert!(doc.hover_fill_sites.contains(&site));
}
