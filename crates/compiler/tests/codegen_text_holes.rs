//! Text holes that may be set once (E544, A225 Rule B): a bare name that
//! reads as no signal and names no snippet gets a `Document` check, a
//! sealed-type check and the text set once inside `batch`, with the
//! effect after each `else`; every other hole keeps its effect alone,
//! with no check.

use crate::common_codegen as codegen;

use codegen::{assert_has, generated_with, squashed};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "the hole's path is chosen in crates/compiler/src/codegen/text.rs; reproduce: cargo nextest run -p vapors-compiler codegen_text_holes";

const SCRIPT: &str = "let name = String::from(\"Ada\");\nlet count: Signal<u32> = Signal::new(0);\nlet items: Signal<Vec<u32>> = Signal::new(Vec::new());";
const KNOWN: &str =
    "if ::std::any::TypeId::of::<D>() == ::std::any::TypeId::of::<vapors_elements::Document>() {";
const HOLE: &str = "= &vapors_elements::__wisp::dom::text_hole::Hole(&name);";

/// The code with the `Document` check, the sealed check in it, the set
/// inside `batch` and the effect after each `else`; compared squashed,
/// as the formatter wraps.
fn assert_set_once_on_document(code: &str, set: &str) {
    let (squashed_code, known, set) = (squashed(code), squashed(KNOWN), squashed(set));
    assert_eq!(squashed_code.matches(&known).count(), 1, "{code}; {FIX}");
    let checked = &squashed_code[squashed_code.find(&known).expect("checked")..];
    assert!(
        checked.contains(&squashed(HOLE)),
        "the sealed check:\n{code}; {FIX}"
    );
    let (direct, fallback) = checked
        .split_once(".text_is_sealed(){")
        .expect("a sealed check")
        .1
        .split_once("}else{")
        .expect("an else branch");
    let batched = direct
        .split_once("vapors_signals::batch(||{")
        .map(|(_, inside)| inside);
    assert!(
        batched.is_some_and(|inside| inside.contains(&set)),
        "the set inside `batch`, which flushes as `Effect::new` does:\n{code}; {FIX}"
    );
    assert!(!direct.contains("Effect::new("), "{code}; {FIX}");
    assert!(
        batched.is_some_and(
            |inside| inside.starts_with("vapors_elements::__wisp::dom::kept_dom::keep(dom);")
        ),
        "the scope's shared dom clone, first inside the batch (E554):\n{code}; {FIX}"
    );
    assert_eq!(
        fallback.matches("Effect::new(move||{").count(),
        2,
        "{code}; {FIX}"
    );
}

/// The code with one effect and no check.
fn assert_effect_only(code: &str) {
    assert!(!code.contains("TypeId"), "{code}; {FIX}");
    assert!(!code.contains("text_is_sealed"), "{code}; {FIX}");
    assert_eq!(code.matches("Effect::new(").count(), 1, "{code}; {FIX}");
}

#[test]
fn a_hole_of_a_plain_name_is_set_once_on_document_when_its_type_is_sealed() {
    // When
    let code = generated_with(SCRIPT, "<p>{name}</p>");

    // Then
    assert_has(&code, "let shown = &(name);");
    assert_set_once_on_document(
        &code,
        "dom.borrow_mut().set_text_if_changed(name_text1, &value);",
    );
}

#[test]
fn a_hole_of_a_signal_keeps_its_effect_alone() {
    // When
    let code = generated_with(SCRIPT, "<p>{count}</p>");

    // Then
    assert_has(&code, "let shown = &(count.get());");
    assert_effect_only(&code);
}

#[test]
fn a_hole_of_an_expression_keeps_its_effect_alone() {
    // When
    let code = generated_with(SCRIPT, "<p>{name.len()}</p>");

    // Then
    assert_effect_only(&code);
}

#[test]
fn a_hole_of_a_loop_binding_keeps_its_effect_alone() {
    // When
    let code = generated_with(
        SCRIPT,
        "<ul>{for item in items.get() key=item}<li>{item}</li>{/for}</ul>",
    );

    // Then
    assert_effect_only(&code);
}

#[test]
fn a_loop_binding_that_shadows_a_plain_name_keeps_its_effect() {
    // When
    let code = generated_with(
        SCRIPT,
        "<ul>{for name in items.get() key=name}<li>{name}</li>{/for}</ul>",
    );

    // Then
    assert_effect_only(&code);
}

#[test]
fn a_plain_name_that_shadows_a_signal_keeps_its_effect() {
    // Given
    let script =
        "let label: Signal<String> = Signal::new(String::new());\nlet label = label.get();";

    // When
    let code = generated_with(script, "<p>{label}</p>");

    // Then
    assert_effect_only(&code);
}

#[test]
fn a_reactive_prop_keeps_its_effect_and_a_plain_prop_is_set_once() {
    // Given
    let script = "#[prop] let live: Signal<u32> = Signal::new(0);\n#[prop] let name: String = String::new();";

    // When
    let live = generated_with(script, "<p>{live}</p>");
    let plain = generated_with(script, "<p>{name}</p>");

    // Then
    assert_effect_only(&live);
    assert_set_once_on_document(&plain, ".set_text_if_changed(name_text1, &value);");
}

#[test]
fn a_hole_in_a_snippet_body_keeps_its_effect_as_its_dom_is_dyn() {
    // When
    let code = generated_with(
        SCRIPT,
        "<div>{snippet tag(label: String)}<b>{name}</b><i>{label}</i>{/snippet}{render tag(name.clone())}</div>",
    );

    // Then
    assert!(!code.contains("TypeId"), "{code}; {FIX}");
    assert_eq!(code.matches("Effect::new(").count(), 2, "{code}; {FIX}");
}

#[test]
fn an_author_binding_named_hole_is_not_shadowed_by_the_probe() {
    // Given
    let script = "let hole = String::from(\"pit\");";

    // When
    let code = generated_with(script, "<p>{hole}</p>");

    // Then
    assert_has(
        &code,
        "= &vapors_elements::__wisp::dom::text_hole::Hole(&hole);",
    );
    assert!(
        !code.contains("let hole = &vapors_elements"),
        "the probe takes a fresh name, not the author's `hole`:\n{code}; {FIX}"
    );
}

#[test]
fn the_probe_import_allows_the_trait_its_hole_does_not_use() {
    // When
    let code = generated_with(SCRIPT, "<p>{name}</p>");

    // Then
    assert_has(&code, "#[allow(unused_imports, reason =");
}
