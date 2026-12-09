//! A paint holding live content (a `gpu-surface`, whose pixels change
//! with no update) reports its damage unknown even at its own revision:
//! a renderer that drew it must draw it again in full.

use crate::support;

use support::{document, element, viewport};
use vapors_dom::Dom;

#[test]
fn a_paint_with_a_surface_reports_unknown_damage_at_its_own_revision() {
    // Given: a page with a surface, updated twice with no change between
    let mut doc = document();
    let body = doc.body();
    let surface = element(&mut doc, body, "gpu-surface", "view");
    doc.set_attribute(surface, "name", "track");
    let css = "body { margin: 0; } .view { display: block; width: 20px; height: 20px; }";
    doc.add_stylesheet("app.css", css).expect("parses");
    doc.update(viewport(200.0, 200.0)).expect("updates");
    doc.update(viewport(200.0, 200.0)).expect("updates");

    // When
    let painted = doc.painted().unwrap();
    let damage = painted.damage_since(painted.revision());

    // Then
    assert_eq!(damage, None);
}
