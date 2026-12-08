//! Each template element gets a `static` `StyleKey` at file level and
//! is created with `create_keyed_element(&KEY)`: the scope attribute,
//! `class` and `style` come from the key, so no `set_attribute` is
//! emitted for them, and a `class:` directive toggles through
//! `toggle_classes`.

use crate::common_codegen as codegen;

use codegen::{assert_has, assert_lacks, at, generated, generated_with};

const SCRIPT: &str = "let on: Signal<bool> = Signal::new(false);";

const STYLED: &str = "<style>\n.card { color: red; }\n</style>\n<div class=\"card wide\" style=\"width: 8px\" title=\"t\"></div>";

#[test]
fn an_element_is_created_from_its_key_with_site_scope_tag_classes_and_style() {
    // When
    let code = generated(STYLED);

    // Then: the <div> is at line 4, column 1 of counter.wisp
    assert_has(
        &code,
        "static KEY_DIV0: vapors_elements::__wisp::dom::StyleKey = vapors_elements::__wisp::dom::StyleKey { site: concat!(env!(\"CARGO_PKG_NAME\"), \"/\", \"counter.wisp:4:1\"), scope: Some(SCOPE), tag: \"div\", classes: &[\"card\", \"wide\"], toggles: &[], style: Some(\"width: 8px\"), attributes: &[(\"title\", \"t\")], bound: &[], winners: vapors_elements::__wisp::dom::Winners::Compiled(&WINNERS_DIV0) };",
    );
    assert_has(
        &code,
        "let div0 = dom.borrow_mut().create_keyed_element(&KEY_DIV0);",
    );
    assert_lacks(&code, "create_element(");
    for fixed in [
        "\"class\"",
        "\"style\"",
        "\"title\"",
        "SCOPE_ATTRIBUTE, SCOPE",
    ] {
        assert_lacks(&code, &format!("set_attribute(div0, {fixed}"));
    }
}

#[test]
fn only_literal_attributes_go_in_the_key_the_rest_are_set_as_before() {
    // Given: a literal, an expression, a listener and a binding
    let code = generated_with(
        "let x: Signal<String> = Signal::new(String::new());\nlet f = || {};",
        "<input type=\"text\" id={x} onclick={f} bind:value={x} />",
    );

    // Then
    assert_has(&code, "attributes: &[(\"type\", \"text\")]");
    assert_lacks(&code, "set_attribute(input0, \"type\"");
    assert_has(&code, "set_attribute_if_changed(input0, \"id\", &value);");
    assert_has(&code, "listen(input0, \"click\"");
}

#[test]
fn the_keys_are_file_level_statics_before_mount() {
    // When
    let code = generated(STYLED);

    // Then
    assert!(
        at(&code, "static KEY_DIV0") < at(&code, "fn mount_before"),
        "{code}"
    );
}

#[test]
fn a_component_without_a_style_has_keys_without_scope() {
    // When
    let code = generated("<span></span>");

    // Then
    assert_has(
        &code,
        "scope: None, tag: \"span\", classes: &[], toggles: &[], style: None",
    );
    assert_lacks(&code, "Some(SCOPE)");
}

#[test]
fn class_directives_name_the_keys_toggles_and_one_effect_toggles_them() {
    // When
    let code = generated_with(
        SCRIPT,
        "<div class=\"card\" class:lit={on.get()} class:dim={!on.get()}></div>",
    );

    // Then
    assert_has(&code, "classes: &[\"card\"], toggles: &[\"lit\", \"dim\"]");
    assert_has(
        &code,
        "dom.borrow_mut().toggle_classes(div0, &[(\"lit\", on.get()), (\"dim\", !on.get())]);",
    );
    assert_lacks(&code, "class_names(");
    assert_lacks(&code, "\"class\"");
    assert_eq!(code.matches("Effect::new(").count(), 1, "{code}");
}

#[test]
fn every_element_gets_its_own_key_named_after_its_node() {
    // When
    let code = generated("<ul><li class=\"a\"></li><li class=\"b\"></li></ul>");

    // Then
    assert_has(&code, "static KEY_UL0:");
    assert_has(&code, "static KEY_LI1:");
    assert_has(&code, "static KEY_LI2:");
    assert_has(&code, "create_keyed_element(&KEY_LI2)");
}

#[test]
fn a_literal_id_is_fixed_by_the_key_and_an_expression_id_is_not() {
    // When
    let literal = generated("<div id=\"main\"></div>");
    let expression = generated_with(
        "let x: Signal<String> = Signal::new(String::new());",
        "<div id={x}></div>",
    );

    // Then
    assert_has(&literal, "attributes: &[(\"id\", \"main\")]");
    assert_lacks(&literal, "set_attribute(");
    assert_has(&expression, "attributes: &[]");
    assert_has(
        &expression,
        "set_attribute_if_changed(div0, \"id\", &value);",
    );
}

#[test]
fn fixed_flex_text_hint_requires_two_absolute_axes_and_one_text_child() {
    // Given
    let sheet = "<style>.box { display:flex;width:36px;height:36px; }</style>";
    // When
    let positive = generated(&format!("{sheet}<div class=\"box\">AB</div>"));
    // Then
    assert_has(&positive, "create_fixed_text_element(&KEY_DIV0)");
    for source in [
        format!("{sheet}<div class=\"box\"><span>AB</span></div>"),
        sheet.replace("36px;height", "50%;height") + "<div class=\"box\">AB</div>",
        sheet.replace("height:36px", "height:auto") + "<div class=\"box\">AB</div>",
    ] {
        assert_lacks(&generated(&source), "create_fixed_text_element(");
    }
}

#[test]
fn two_text_items_in_a_baseline_flex_row_carry_the_layout_hint() {
    // Given
    let sheet =
        "<style>.person { display:flex; align-items:baseline; height:20px; gap:8px; }</style>";
    let row = "<div class=\"person\"><span>Ada</span><span>07:30</span></div>";
    // When / Then
    assert_has(
        &generated(&format!("{sheet}{row}")),
        "create_baseline_text_row(&KEY_DIV0)",
    );
    for source in [
        format!("{}{row}", sheet.replace("baseline", "center")),
        format!("{sheet}{}", row.replace("Ada", "<b>Ada</b>")),
    ] {
        assert_lacks(&generated(&source), "create_baseline_text_row(");
    }
}

#[test]
fn only_direct_hover_fill_rules_carry_the_hover_hint() {
    for (selector, declarations, specialized) in [
        (".row:hover", "background-color: red", true),
        (".row:hover", "background-color: red; width: 40px", false),
        (".row", "background-color: red", false),
        (".parent:hover .row", "background-color: red", false),
    ] {
        // Given
        let template = format!(
            "<style>{selector} {{ {declarations}; }}</style><div class=\"parent\"><div class=\"row\"></div></div>"
        );
        // When
        let code = generated(&template);
        // Then
        assert_eq!(code.contains("hint_hover_fill("), specialized, "{template}");
    }
}

#[test]
fn a_hover_fill_site_keeps_its_layout_constructor_and_carries_the_hover_hint() {
    let hover = ".row:hover { background-color: red; }";
    for (layout, row, constructor) in [
        (
            ".row { display:flex; width:36px; height:36px; }",
            "<div class=\"row\">AB</div>",
            "create_fixed_text_element(&KEY_DIV0)",
        ),
        (
            ".row { display:flex; align-items:baseline; height:20px; }",
            "<div class=\"row\"><span>Ada</span><span>07:30</span></div>",
            "create_baseline_text_row(&KEY_DIV0)",
        ),
    ] {
        // Given
        let template = format!("<style>{layout} {hover}</style>{row}");
        // When
        let code = generated(&template);
        // Then
        assert_has(&code, constructor);
        assert_has(&code, "dom.borrow_mut().hint_hover_fill(div0);");
    }
}
