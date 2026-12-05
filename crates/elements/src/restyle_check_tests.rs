use vapors_css::cascade::ComputedStyle;
use vapors_text::FontSystem;

use super::differing_property;
use crate::document::Document;
use crate::update::Viewport;

/// The styles of two elements, one per class, under `css`.
fn styles(css: &str, classes: [&str; 2]) -> [ComputedStyle; 2] {
    use vapors_dom::Dom;
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let nodes = classes.map(|class| {
        let node = doc.create_element("div");
        doc.set_attribute(node, "class", class);
        doc.append(body, node);
        node
    });
    doc.add_stylesheet("t.css", css).expect("parses");
    let viewport = Viewport {
        width: 100.0,
        height: 100.0,
        scale: 1.0,
    };
    doc.update(viewport).expect("updates");
    nodes.map(|node| doc.computed_style(node).expect("styled").clone())
}

#[test]
fn an_element_that_stopped_matching_a_rule_names_the_kept_value() {
    // Given: the kept style has the rule's `color`, the fresh one has not
    let [kept, fresh] = styles(".on { color: red; }", ["on", "off"]);

    // When
    let message = differing_property(Some(&kept), &fresh);

    // Then
    assert!(
        message.starts_with('`') && message.contains(" fresh, ") && message.ends_with(" kept"),
        "{message}"
    );
    assert!(!message.contains("no kept style"), "{message}");
}

#[test]
fn a_difference_outside_the_longhands_is_not_called_a_missing_style() {
    // Given: only a custom property differs
    let [kept, fresh] = styles(".on { --x: 1; }", ["on", "off"]);

    // When
    let message = differing_property(Some(&kept), &fresh);

    // Then
    assert!(message.starts_with("the longhands are equal"), "{message}");
}

#[test]
fn an_element_with_no_kept_style_says_so() {
    let [_, fresh] = styles("", ["a", "b"]);

    assert_eq!(differing_property(None, &fresh), "no kept style");
}

fn at(width: f32) -> Viewport {
    Viewport {
        width,
        height: 300.0,
        scale: 1.0,
    }
}

#[test]
fn a_resize_mismatch_names_both_sizes_the_fix_and_the_reproduction() {
    // When
    let message = super::resized_fix(at(400.0), at(600.0));

    // Then: a candidate, not a verdict, with what to run
    let sizes = "from 400x300 at scale 1 to 600x300 at scale 1";
    assert!(message.contains(sizes), "{message}");
    assert!(message.contains("If this style depends"), "{message}");
    assert!(message.contains("`viewport_reads::note`"), "{message}");
    let run = "update the page at 400x300 at scale 1, then at 600x300 at scale 1";
    assert!(message.contains(run), "{message}");
}

/// The comparison runs after a size change that kept the styles, and
/// names the size they were kept from. The stale style is made with
/// `set_primary_input` after a first update, which marks nothing
/// (docs/plans/resize-keeps-styles.md, 4.2): the fresh style matches
/// `(pointer: coarse)`, the kept one does not.
#[cfg(debug_assertions)]
#[test]
#[should_panic(
    expected = "The viewport's size changed from 400x300 at scale 1 to 600x300 at scale 1"
)]
fn a_style_left_stale_panics_at_the_next_kept_size_change() {
    use crate::viewport_signals::{PrimaryInput, set_primary_input};

    // Given: a page styled for a mouse, then told the input is coarse
    let mut doc = Document::new(FontSystem::bundle_only());
    let css = "@media (pointer: coarse) { body { color: red; } }";
    doc.add_stylesheet("t.css", css).expect("parses");
    doc.update(at(400.0)).expect("updates");
    set_primary_input(PrimaryInput::from_media(true, false, false));

    // When: no style read the size, so the styles are kept
    let _ = doc.update(at(600.0));
}
