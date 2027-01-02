//! What a subtree with a template of its own adds to the generated
//! code: its template static, and a hand-over placing the instance's
//! root where the subtree's root goes, around the subtree's
//! node-by-node code, which stays.

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/compiler/src/codegen/instance_subtree_emit.rs; reproduce: cargo nextest run -p vapors-compiler instance_subtree";

fn generated(text: &str) -> String {
    let component = crate::parse_str("row.wisp", text).expect("parses");
    crate::generate(&component).expect("generates")
}

/// A row: two cells that qualify and a button with a listener.
const MIXED: &str = "<script>let go = || {};\nlet name = String::from(\"n\");</script>\n\
    <div class=\"row\"><div class=\"a\"><span>{name}</span></div>\
    <div class=\"b\"><span>x</span></div><button onclick={go}>x</button></div>";

/// The offset of the tag whose class is `class` in [`MIXED`].
fn offset_of(class: &str) -> usize {
    MIXED
        .find(&format!("<div class=\"{class}\""))
        .expect("the class is in MIXED")
}

#[test]
fn each_qualifying_sibling_gets_a_template_static_of_its_own() {
    // When
    let code = generated(MIXED);

    // Then
    for class in ["a", "b"] {
        let name = format!("static WISP_TEMPLATE_AT{}:", offset_of(class));
        assert!(code.contains(&name), "no {name} in:\n{code}\n{FIX}");
    }
    assert!(
        !code.contains("static WISP_TEMPLATE:"),
        "the component as a whole has no template:\n{code}\n{FIX}"
    );
}

#[test]
fn the_hand_over_fills_the_subtrees_record_and_appends_its_root_to_the_row() {
    // When
    let code = generated(MIXED);

    // Then
    let squashed: String = code.split_whitespace().collect();
    // the mount call itself is named only by instance_emit_tests.rs
    // (factory.toml [imports.__mount_instance])
    let mount = format!("(&WISP_TEMPLATE_AT{},record)", offset_of("a"));
    assert!(squashed.contains(&mount), "no hand-over in:\n{code}\n{FIX}");
    assert!(
        squashed.contains("RecordBuilder::new(1,0") && squashed.contains(".text(&name).finish()"),
        "the cell's hole goes in its record:\n{code}\n{FIX}"
    );
    assert!(
        squashed.contains(".append(div0,compact_root)"),
        "the instance's root is appended to the row:\n{code}\n{FIX}"
    );
}

#[test]
fn the_subtrees_node_by_node_code_stays_beside_the_hand_over() {
    // When
    let code = generated(MIXED);

    // Then: the cells' keys are still created, in the hand-over's else
    let squashed: String = code.split_whitespace().collect();
    let handed = squashed
        .find("letcompact_root=")
        .unwrap_or_else(|| panic!("no hand-over in:\n{code}\n{FIX}"));
    let built = squashed
        .find("create_keyed_element(&KEY_DIV1)")
        .unwrap_or_else(|| panic!("the node-by-node code is gone:\n{code}\n{FIX}"));
    assert!(handed < built, "the hand-over comes first:\n{code}\n{FIX}");
    assert!(
        squashed.contains("create_keyed_element(&KEY_BUTTON"),
        "the button stays node by node:\n{code}\n{FIX}"
    );
}

#[test]
fn a_component_with_a_listener_and_only_leaf_siblings_has_no_template() {
    // When
    let code = generated(
        "<script>let go = || {};</script><div><span>a</span><span onclick={go}>x</span></div>",
    );

    // Then
    assert!(!code.contains("WISP_TEMPLATE"), "{code}\n{FIX}");
}

#[test]
fn mount_before_allows_cognitive_complexity_only_with_a_subtree_hand_over() {
    // Given: a component with subtrees, and one without
    let leaves =
        "<script>let go = || {};</script><div><span>a</span><span onclick={go}>x</span></div>";

    // When
    let (mixed, plain) = (generated(MIXED), generated(leaves));

    // Then
    let lint = "clippy::cognitive_complexity";
    assert!(mixed.contains(lint), "no {lint} on:\n{mixed}\n{FIX}");
    assert!(
        !plain.contains(lint),
        "{lint} without a hand-over:\n{plain}\n{FIX}"
    );
}

#[test]
fn the_hand_over_line_binds_the_root_the_attachment_names() {
    // Then: allowances.rs finds the hand-over by the line that binds ROOT
    assert_eq!(super::HAND_OVER, format!("let {} = ", super::ROOT), "{FIX}");
}
