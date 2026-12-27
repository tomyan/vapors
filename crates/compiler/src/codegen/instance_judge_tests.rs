//! Which components compile to a shared template with one record per
//! instance (E712): a single root element whose subtree is plain
//! elements and text, every value a bare name. Each exclusion keeps
//! today's code and names its reason.

use super::{Refusal, Slot, judge};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/compiler/src/codegen/instance_judge.rs; reproduce: cargo nextest run -p vapors-compiler instance_judge";

fn judged(template: &str) -> Result<Vec<Slot>, Refusal> {
    let component = crate::parse_str("row.wisp", template).expect("parses");
    judge(&component.template).map(|judged| judged.slots)
}

fn refused(template: &str) -> &'static str {
    match judged(template) {
        Err(refusal) => refusal.reason,
        Ok(slots) => panic!("{template:?} was judged instanceable with {slots:?}: {FIX}"),
    }
}

#[test]
fn a_row_of_cells_with_holes_bindings_and_a_toggle_is_instanceable_and_lists_its_slots_in_tree_order()
 {
    // Given: the order row's shape, shortened
    let template = "<div class=\"row\"><div class=\"cell\" style:background-color={back}>{initials}</div>\
        <span class:at-end={at_end}>{name} and {amount}</span></div>";

    // When
    let slots = judged(template).unwrap_or_else(|r| panic!("refused: {r:?}: {FIX}"));

    // Then: nodes are numbered in creation order, root 0
    assert_eq!(
        slots,
        vec![
            Slot::Bound {
                node: 1,
                property: "background-color".into(),
                name: "back".into()
            },
            Slot::Text {
                node: 2,
                name: "initials".into()
            },
            Slot::Toggle {
                node: 3,
                class: "at-end".into(),
                name: "at_end".into()
            },
            Slot::Text {
                node: 4,
                name: "name".into()
            },
            Slot::Text {
                node: 6,
                name: "amount".into()
            },
        ],
        "{FIX}"
    );
}

#[test]
fn a_template_with_two_root_elements_is_refused() {
    assert_eq!(
        refused("<div>{a}</div><div>{b}</div>"),
        "one root element",
        "{FIX}"
    );
}

#[test]
fn a_root_that_is_a_component_is_refused() {
    // (top-level text does not parse, so a component is the other root)
    assert_eq!(refused("<Card />"), "one root element", "{FIX}");
}

#[test]
fn a_listener_is_refused() {
    assert_eq!(
        refused("<div><span onclick={go}>x</span></div>"),
        "listener",
        "{FIX}"
    );
}

#[test]
fn bind_this_is_refused() {
    assert_eq!(
        refused("<div bind:this={node}>x</div>"),
        "bind:this",
        "{FIX}"
    );
}

#[test]
fn a_property_binding_is_refused() {
    assert_eq!(
        refused("<div><span bind:value={v}></span></div>"),
        "binding",
        "{FIX}"
    );
}

#[test]
fn an_attribute_other_than_class_or_style_is_refused() {
    // id is query and fragment state, title a tooltip and an accessible name
    assert_eq!(refused("<div id=\"a\">x</div>"), "attribute", "{FIX}");
    assert_eq!(
        refused("<div><span title={t}>x</span></div>"),
        "attribute",
        "{FIX}"
    );
}

#[test]
fn an_interactive_or_semantic_tag_is_refused() {
    // focus, activation, a role or replaced content needs the element itself
    for tag in ["button", "a", "h1", "li", "label", "svg"] {
        assert_eq!(
            refused(&format!("<div><{tag}></{tag}></div>")),
            "tag",
            "{tag}: {FIX}"
        );
    }
    for void in ["input", "img"] {
        assert_eq!(
            refused(&format!("<div><{void} /></div>")),
            "tag",
            "{void}: {FIX}"
        );
    }
}

#[test]
fn control_flow_a_component_and_a_snippet_are_refused() {
    assert_eq!(
        refused("<div>{if a}<span>x</span>{/if}</div>"),
        "block",
        "{FIX}"
    );
    assert_eq!(
        refused("<div>{for r in rows key=r}<span>x</span>{/for}</div>"),
        "block",
        "{FIX}"
    );
    assert_eq!(refused("<div><Card /></div>"), "component", "{FIX}");
}

#[test]
fn a_value_that_is_not_a_bare_name_is_refused() {
    // an expression may read a signal at mount; a bare name of a script
    // local is checked for that by codegen and its type by rustc
    assert_eq!(refused("<div>{count.get()}</div>"), "expression", "{FIX}");
    assert_eq!(
        refused("<div style:width={w * 2.0}>x</div>"),
        "expression",
        "{FIX}"
    );
    assert_eq!(
        refused("<div class:on={!off}>x</div>"),
        "expression",
        "{FIX}"
    );
}

#[test]
fn a_window_tag_is_refused() {
    assert_eq!(
        refused("<vapors:window onkeydown={k} /><div>x</div>"),
        "window",
        "{FIX}"
    );
}

#[test]
fn a_template_of_more_than_64_toggles_in_all_is_refused() {
    // Given: 7 elements of 10 toggles each, each within a key's 64; the
    // record keeps the whole template's toggles as the bits of one u64
    let toggles: Vec<String> = (0..10).map(|t| format!("class:t{t}={{on}}")).collect();
    let cell = format!("<span {}>x</span>", toggles.join(" "));
    let template = format!("<div>{}</div>", cell.repeat(7));

    // Then
    assert_eq!(refused(&template), "more than 64 toggles", "{FIX}");
}

#[test]
fn a_template_of_exactly_64_toggles_in_all_is_admitted() {
    // Given: 8 elements of 8 toggles each, the record's 64 bits in all
    let toggles: Vec<String> = (0..8).map(|t| format!("class:t{t}={{on}}")).collect();
    let cell = format!("<span {}>x</span>", toggles.join(" "));
    let template = format!("<div>{}</div>", cell.repeat(8));

    // When
    let judged = judged(&template);

    // Then
    assert!(
        judged.is_ok(),
        "{template:?} was refused: {:?}\n{FIX}",
        judged.err()
    );
}
