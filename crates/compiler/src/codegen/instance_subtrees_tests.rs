//! Which subtrees of a component not instanceable as a whole get a
//! template of their own: the largest outside a block that the judge
//! admits, holding an element, reading no signal.

use std::fmt::Write as _;

use super::subtrees;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/compiler/src/codegen/instance_subtrees.rs; reproduce: cargo nextest run -p vapors-compiler instance_subtrees";

/// The class of each subtree root `text`'s template selects, in source
/// order; `count` is the one script name that is a signal.
fn selected(text: &str) -> Vec<String> {
    let component = crate::parse_str("row.wisp", text).expect("parses");
    let risks = super::super::instance_subtree_style::risks(component.style.as_ref());
    let found = subtrees(&component.template, &|name| name == "count", &risks);
    found.keys().map(|&offset| class_at(text, offset)).collect()
}

/// The `class="…"` value of the tag opening at `offset` in `text`.
fn class_at(text: &str, offset: usize) -> String {
    let tag = &text[offset..];
    let tag = &tag[..tag.find('>').expect("a tag closes")];
    let value = tag.split("class=\"").nth(1).expect("the tag has a class");
    value[..value.find('"').expect("the class closes")].to_owned()
}

const SCRIPT: &str = "<script>let go = || {};\nlet name = String::new();\n\
                      let count: Signal<i32> = Signal::new(0);\nlet shown = true;</script>";

#[test]
fn each_sibling_holding_elements_beside_a_listener_gets_a_template() {
    // Given
    let text = format!(
        "{SCRIPT}<div class=\"row\"><div class=\"a\"><span>{{name}}</span></div>\
         <div class=\"b\"><span>x</span></div><button class=\"go\" onclick={{go}}>x</button></div>"
    );

    // When
    let found = selected(&text);

    // Then
    assert_eq!(found, ["a", "b"], "{FIX}");
}

#[test]
fn siblings_beside_many_dynamic_children_each_get_a_template() {
    // Given: a listener, a block and a signal's hole among the siblings
    let text = format!(
        "{SCRIPT}<div class=\"row\"><button class=\"go\" onclick={{go}}>x</button>\
         <div class=\"a\"><span>x</span></div>{{if shown}}<span>y</span>{{/if}}\
         <div class=\"b\"><span>x</span></div><span class=\"c\">{{count}}</span>\
         <div class=\"d\"><p><span>z</span></p></div></div>"
    );

    // When
    let found = selected(&text);

    // Then
    assert_eq!(found, ["a", "b", "d"], "{FIX}");
}

#[test]
fn a_leaf_sibling_gets_no_template() {
    // Given
    let text = format!(
        "{SCRIPT}<div class=\"row\"><span class=\"a\">{{name}}</span>\
         <button class=\"go\" onclick={{go}}>x</button></div>"
    );

    // When
    let found = selected(&text);

    // Then
    assert!(found.is_empty(), "{found:?}\n{FIX}");
}

#[test]
fn the_largest_admitted_subtree_is_selected_not_its_parts() {
    // Given: cell `a` holds a listener; its other child `inner` qualifies
    let text = format!(
        "{SCRIPT}<div class=\"row\"><div class=\"a\"><button class=\"go\" onclick={{go}}>x</button>\
         <div class=\"inner\"><div class=\"deep\"><span>x</span></div></div></div></div>"
    );

    // When
    let found = selected(&text);

    // Then
    assert_eq!(found, ["inner"], "{FIX}");
}

#[test]
fn a_subtree_reading_a_signal_is_not_selected_but_its_qualifying_parts_are() {
    // Given
    let text = format!(
        "{SCRIPT}<div class=\"row\"><div class=\"a\"><span>{{count}}</span>\
         <p class=\"p\"><span>x</span></p></div></div>"
    );

    // When
    let found = selected(&text);

    // Then
    assert_eq!(found, ["p"], "{FIX}");
}

#[test]
fn an_element_inside_a_block_is_never_selected() {
    // Given
    let text = format!(
        "{SCRIPT}<div class=\"row\">{{if shown}}<div class=\"a\"><span>x</span></div>{{/if}}\
         <button class=\"go\" onclick={{go}}>x</button></div>"
    );

    // When
    let found = selected(&text);

    // Then
    assert!(found.is_empty(), "{found:?}\n{FIX}");
}

#[test]
fn a_component_instanceable_as_a_whole_has_no_subtrees() {
    // Given
    let text =
        format!("{SCRIPT}<div class=\"row\"><div class=\"a\"><span>{{name}}</span></div></div>");

    // When
    let found = selected(&text);

    // Then
    assert!(found.is_empty(), "{found:?}\n{FIX}");
}

/// A list of `rows` rows, each `<div class="rN"><span>x</span></div>`,
/// beside a header, in a `wrap` of one more level when `nested`.
fn list_page(rows: usize, nested: bool) -> String {
    let rows = (0..rows).fold(String::new(), |mut all, n| {
        let _ = write!(all, "<div class=\"r{n}\"><span>x</span></div>");
        all
    });
    let list = format!("<div class=\"list\">{rows}</div>");
    let list = if nested {
        format!("<div class=\"wrap\">{list}</div>")
    } else {
        list
    };
    format!("<div class=\"head\"></div>{list}")
}

#[test]
fn a_list_of_as_many_rows_as_a_lane_frames_stays_ordinary_and_each_row_gets_a_template() {
    // Given: 32 rows, the fewest a lane frames
    let rows = vapors_dom::instance::FRAMED_CHILDREN;
    let (flat, nested) = (list_page(rows, false), list_page(rows, true));

    // When
    let (flat, nested) = (selected(&flat), selected(&nested));

    // Then: neither the list nor its wrapper is a template's root
    let each: Vec<String> = (0..rows).map(|n| format!("r{n}")).collect();
    assert_eq!(flat, each, "{FIX}");
    assert_eq!(nested, each, "{FIX}");
}

#[test]
fn a_list_of_fewer_rows_than_a_lane_frames_is_one_template() {
    // Given
    let text = list_page(vapors_dom::instance::FRAMED_CHILDREN - 1, false);

    // When
    let found = selected(&text);

    // Then
    assert_eq!(found, ["list"], "{FIX}");
}
