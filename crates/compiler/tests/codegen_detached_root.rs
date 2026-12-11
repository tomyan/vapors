//! A builder's root is placed once it is whole (built detached) only when
//! nothing below it can see a node during the build
//! (`codegen/detached_root.rs`); otherwise it is placed first, as before.

use crate::common_codegen as codegen;

use codegen::{generated_with, squashed};

const SCRIPT: &str = "let field: Signal<Option<NodeId>> = Signal::new(None);\nlet shown: Signal<bool> = Signal::new(true);\nlet note = move |_node: NodeId| String::new();\nlet rows: Signal<std::collections::BTreeMap<i32, NodeId>> = Signal::new(std::collections::BTreeMap::new());";

/// Whether the root `div0` is not placed at its creation, so goes into
/// the document once it is whole.
fn built_detached(script: &str, template: &str) -> bool {
    // a hover hint follows a creation in either order (`style_key.rs`)
    let code = squashed(&generated_with(script, template))
        .replace("dom.borrow_mut().hint_hover_fill(div0);", "");
    let created = "letdiv0=dom.borrow_mut().create_keyed_element(&KEY_DIV0);";
    let placed = "dom.borrow_mut().insert_before(parent,div0,before);";
    assert!(
        code.contains(created) && code.contains(placed),
        "no root div0 placed in:\n{code}"
    );
    !code.contains(&format!(
        "{created}dom.borrow_mut().insert_before(parent,div0,before);"
    ))
}

#[test]
fn a_root_with_nothing_below_that_sees_nodes_is_built_detached() {
    for template in [
        r#"<div class="row"><span class="a">x</span><span>{shown.get()}</span></div>"#,
        r"<div bind:this={field}><span>x</span></div>",
        r"<div><span onclick={move || shown.set(false)}>x</span>{if shown.get()}<i>y</i>{/if}</div>",
    ] {
        assert!(built_detached(SCRIPT, template), "{template}");
    }
}

/// What below a root can see a node during the build, and a template
/// with it.
const SEEING: [(&str, &str); 15] = [
    (
        "bind:this below the root",
        r"<div><span bind:this={field}>x</span></div>",
    ),
    (
        "bind:this in an {if}",
        r"<div>{if shown.get()}<i bind:this={field}>y</i>{/if}</div>",
    ),
    (
        "bind:this in an {else}",
        r"<div>{if shown.get()}<i>y</i>{else}<b bind:this={field}>n</b>{/if}</div>",
    ),
    (
        "bind:this in a {for}",
        r"<div>{for r in vec![1] key=r}<i bind:this={rows}>y</i>{/for}</div>",
    ),
    (
        "bind:this in a snippet declared below",
        r"<div>{snippet s()}<i bind:this={field}>y</i>{/snippet}<b>x</b></div>",
    ),
    ("a component tag", r"<div><Other /></div>"),
    (
        "a render",
        r"<div>{snippet s()}<i>y</i>{/snippet}{render s()}</div>",
    ),
    (
        "the root's attribute naming parent",
        r"<div title={note(parent)}><span>x</span></div>",
    ),
    (
        "an attribute below naming parent",
        r"<div><span title={note(parent)}>x</span></div>",
    ),
    (
        "a text hole naming dom",
        r"<div><span>{dom.borrow().current_text(parent).is_some()}</span></div>",
    ),
    (
        "a text hole naming a generated node",
        r"<div><span>{note(div0)}</span></div>",
    ),
    (
        "an {if} condition naming roots",
        r"<div>{if roots.is_empty()}<i>y</i>{/if}</div>",
    ),
    (
        "a {for} iterable naming parent",
        r"<div>{for r in vec![note(parent)] key=r.clone()}<i>y</i>{/for}</div>",
    ),
    (
        "a {for} key naming before",
        r"<div>{for r in vec![1] key=(r, before)}<i>y</i>{/for}</div>",
    ),
    (
        "a {for} body naming parent",
        r"<div>{for r in vec![1] key=r}<span title={note(parent)}>x</span>{/for}</div>",
    ),
];

#[test]
fn a_root_with_something_below_that_sees_nodes_is_placed_first() {
    for (case, template) in SEEING {
        let script = if case == "a component tag" {
            format!("use crate::other::{{Other, OtherProps}};\n{SCRIPT}")
        } else {
            SCRIPT.to_owned()
        };
        assert!(!built_detached(&script, template), "{case}: {template}");
    }
}

#[test]
fn a_script_with_a_dispatcher_places_every_root_first() {
    // Given: the generated dispatcher names dom
    let script = format!("{SCRIPT}\n#[dispatcher(pick)]\nlet events;");

    // Then
    assert!(!built_detached(&script, r"<div><span>x</span></div>"));
}

#[test]
fn a_script_naming_dom_places_every_root_first() {
    // Given
    let script =
        format!("{SCRIPT}\nlet peek = move || dom.borrow().current_text(parent).is_some();");

    // Then
    assert!(!built_detached(&script, r"<div><span>x</span></div>"));
}
