//! Finding the dashboard's elements and reading their boxes.
use crate::app::Mounted;
pub use crate::headless::{Rect, by_class, click, rect, refresh, refresh_at, with_rows};
use vapors_dom::NodeId;
use vapors_elements::Document;

/// The dashboard mounted and laid out at the spec's window size.
pub fn laid_out() -> Mounted {
    with_rows(FEED_ROWS)
}

/// Messages of the feed the tests mount.
pub const FEED_ROWS: usize = 6;

/// The text inside `node`, its descendants' joined.
pub fn text(doc: &Document, node: NodeId) -> String {
    let mut out = String::new();
    for child in doc.children(node) {
        out += doc.text(child).unwrap_or_default();
        out += &text(doc, child);
    }
    out
}

/// A `0xRRGGBB` colour, opaque, as the scene holds it.
pub fn rgb(color: u32) -> vapors_scene::Color {
    let [_, r, g, b] = color.to_be_bytes();
    vapors_scene::Color::from_rgba8(r, g, b, 255)
}

/// A `0xAARRGGBB` colour as vapors prints it.
pub fn css(color: u32) -> String {
    let [_, r, g, b] = color.to_be_bytes();
    format!("rgb({r} {g} {b})")
}

/// The computed `property` of the `nth` element with class `class`, as CSS.
pub fn paint(mounted: &Mounted, class: &str, nth: usize, property: &str) -> String {
    let doc = mounted.document.borrow();
    let style = doc
        .computed_style(by_class(&doc, class)[nth])
        .expect("styled");
    style.get_by_name(property).expect("a property").to_css()
}
