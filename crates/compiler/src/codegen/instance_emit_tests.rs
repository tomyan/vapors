//! What an instanceable component's generated code holds (E712): a
//! template static listing each node with its key, parent and slots,
//! and a branch in the mount that fills the instance's record in slot
//! order and hands both to a dom taking instances, before the
//! node-by-node code, which stays for every other dom.

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/compiler/src/codegen/instance_emit.rs; reproduce: cargo nextest run -p vapors-compiler instance_emit";

fn generated(text: &str) -> String {
    let component = crate::parse_str("row.wisp", text).expect("parses");
    crate::generate(&component).expect("generates")
}

/// A row: script locals, a hole, a binding, a toggle and a literal.
const ROW: &str = "<script>\nuse vapors_elements::__wisp::dom::Rgba;\n#[prop] let index: usize = 0;\n\
    let name = format!(\"row {index}\");\nlet back = Rgba::rgb(1, 2, 3);\nlet wide = index > 2;\n</script>\n\
    <style>.row { height: 20px; } .cell { width: 10px; } .wide { width: 20px; }</style>\n\
    <div class=\"row\"><div class=\"cell\" style:background-color={back} class:wide={wide}>{name} x</div></div>";

#[test]
fn an_instanceable_component_lists_its_nodes_in_a_template_with_keys_and_parents() {
    // When
    let code = generated(ROW);

    // Then: root, cell, the hole and the literal, in creation order
    let template = code
        .split("static WISP_TEMPLATE")
        .nth(1)
        .unwrap_or_else(|| panic!("no template static in:\n{code}\n{FIX}"));
    let kinds: Vec<&str> = [
        "key: &KEY_DIV0",
        "key: &KEY_DIV1",
        "TemplateKind::Hole(0u16)",
        "TemplateKind::Literal(\" x\")",
    ]
    .into_iter()
    .filter(|part| template.contains(part))
    .collect();
    assert_eq!(kinds.len(), 4, "template:\n{template}\n{FIX}");
    assert!(
        template.contains("parent: Some(1u16)"),
        "the hole's parent is the cell:\n{template}\n{FIX}"
    );
}

#[test]
fn the_record_is_filled_in_slot_order_and_the_mount_hands_it_over_before_building_nodes() {
    // When
    let code = generated(ROW);

    // Then
    let squashed: String = code.split_whitespace().collect();
    assert!(squashed.contains("RecordBuilder::new(1,1"), "{code}\n{FIX}");
    assert!(
        squashed.contains(".text(&name)") && squashed.contains(".toggle(wide)"),
        "the hole and the toggle go in the record:\n{code}\n{FIX}"
    );
    assert!(
        code.contains("BoundValue::Color(back)"),
        "the bound colour goes in the record:\n{code}\n{FIX}"
    );
    let handed = code
        .find("__mount_instance(&WISP_TEMPLATE")
        .unwrap_or_else(|| panic!("no hand-over in:\n{code}\n{FIX}"));
    let built = code
        .find("create_keyed_element(&KEY_DIV0")
        .unwrap_or_else(|| panic!("the node-by-node code is gone:\n{code}\n{FIX}"));
    assert!(
        handed < built,
        "the hand-over comes first, the node-by-node code stays after it\n{FIX}"
    );
    assert!(
        code.contains("__instances()"),
        "asked only of a dom that takes instances:\n{code}\n{FIX}"
    );
}

#[test]
fn a_component_with_a_listener_has_no_template() {
    let code = generated("<script>let go = || {};</script><div><span onclick={go}>x</span></div>");
    assert!(!code.contains("WISP_TEMPLATE"), "{code}\n{FIX}");
}

#[test]
fn a_hole_that_reads_a_signal_keeps_the_component_node_by_node() {
    // a signal's hole changes after mount: its effect must stay
    let code =
        generated("<script>let count: Signal<i32> = Signal::new(0);</script><div>{count}</div>");
    assert!(!code.contains("WISP_TEMPLATE"), "{code}\n{FIX}");
}

#[test]
fn a_whole_component_hand_over_allows_cognitive_complexity_on_its_mount() {
    // Given: six set-once holes, each adding two branches to the
    // node-by-node code beside the hand-over (clippy scores 14 of 12)
    let holes = "<script>\nlet (a, b, c, d, e, f) = (1, 2, 3, 4, 5, 6);\n</script>\n\
                 <div><span>{a}{b}</span><span>{c}{d}</span><span>{e}{f}</span></div>";

    // When
    let code = generated(holes);

    // Then
    let lint = "clippy::cognitive_complexity";
    assert!(
        code.contains("__instances()"),
        "no hand-over in:\n{code}\n{FIX}"
    );
    assert!(code.contains(lint), "no {lint} on:\n{code}\n{FIX}");
}

#[test]
fn a_mount_with_set_once_holes_and_no_hand_over_allows_cognitive_complexity() {
    // Given: six set-once holes in an element with a listener, so the
    // component has no template and no subtree
    let holes = "<script>\nlet go = || {};\nlet (a, b, c, d, e, f) = (1, 2, 3, 4, 5, 6);\n</script>\n\
                 <div onclick={go}>{a}{b}{c}{d}{e}{f}</div>";

    // When
    let code = generated(holes);

    // Then
    let lint = "clippy::cognitive_complexity";
    assert!(
        !code.contains("__instances()"),
        "a hand-over in:\n{code}\n{FIX}"
    );
    assert!(code.contains(lint), "no {lint} on:\n{code}\n{FIX}");
}
