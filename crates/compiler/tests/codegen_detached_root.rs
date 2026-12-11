//! A builder's root is placed once it is whole (built detached) only when
//! nothing below it can see a node during the build
//! (`codegen/detached_root.rs`); otherwise it is placed first, as before.

use crate::common_codegen as codegen;

use codegen::{generated_with, squashed};

const SCRIPT: &str = "let field: Signal<Option<NodeId>> = Signal::new(None);\nlet shown: Signal<bool> = Signal::new(true);";

/// Whether the root `div0` is not placed at its creation, so goes into
/// the document once it is whole.
fn built_detached(script: &str, template: &str) -> bool {
    let code = squashed(&generated_with(script, template));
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

#[test]
fn a_root_with_something_below_that_sees_nodes_is_placed_first() {
    let cases = [
        (
            "bind:this below the root",
            r"<div><span bind:this={field}>x</span></div>",
        ),
        (
            "bind:this in a nested block",
            r"<div>{if shown.get()}<i bind:this={field}>y</i>{/if}</div>",
        ),
        ("a component tag", r"<div><Other /></div>"),
        (
            "a render",
            r"<div>{snippet s()}<i>y</i>{/snippet}{render s()}</div>",
        ),
        (
            "an expression naming dom",
            r"<div><span>{dom.borrow().current_text(parent).is_some()}</span></div>",
        ),
    ];
    for (case, template) in cases {
        let script = if case == "a component tag" {
            format!("use crate::other::{{Other, OtherProps}};\n{SCRIPT}")
        } else {
            SCRIPT.to_owned()
        };
        assert!(!built_detached(&script, template), "{case}: {template}");
    }
}

#[test]
fn a_script_naming_dom_places_every_root_first() {
    // Given
    let script =
        format!("{SCRIPT}\nlet peek = move || dom.borrow().current_text(parent).is_some();");

    // Then
    assert!(!built_detached(&script, r"<div><span>x</span></div>"));
}
