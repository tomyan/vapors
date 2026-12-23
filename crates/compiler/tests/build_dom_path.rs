//! How a built file names the dom crate, and the comment saying so.

use crate::common_build as build;

use build::{dirs, read, write};
use vapors_compiler::build::{DomPath, Styles, compile_dir_into_with};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "the dom path is applied in crates/compiler/src/build/dom_path.rs and chosen in crates/compiler/src/codegen/text.rs; reproduce: cargo nextest run -p vapors-compiler build_dom_path";

fn built(test: &str, dom: DomPath) -> String {
    let (src, out) = dirs(test);
    write(
        &src,
        "page.wisp",
        "<style>\np { margin: 0; }\n</style>\n<p>x</p>",
    );
    compile_dir_into_with(&src, &out, (Styles::Scoped, dom)).unwrap_or_else(|e| panic!("{e:?}"));
    read(&out.join("wisp/page.rs"))
}

#[test]
fn by_default_the_dom_is_named_through_elements_and_the_file_says_so() {
    // When
    let code = built("dom_default", DomPath::Elements);

    // Then
    assert!(
        code.contains("vapors_elements::__wisp::dom::"),
        "{code}; {FIX}"
    );
    assert!(!code.contains(" vapors_dom::"), "{code}; {FIX}");
    assert!(
        code.contains("// The dom is named through vapors-elements"),
        "{code}; {FIX}"
    );
}

#[test]
fn below_elements_the_dom_is_named_as_vapors_dom_and_the_file_says_so() {
    // When
    let code = built("dom_below", DomPath::VaporsDom);

    // Then
    assert!(code.contains("vapors_dom::StyleKey"), "{code}; {FIX}");
    assert!(!code.contains("__wisp"), "{code}; {FIX}");
    assert!(
        code.contains("// The dom is named as vapors_dom"),
        "{code}; {FIX}"
    );
}

fn built_with_hole(test: &str, dom: DomPath) -> String {
    let (src, out) = dirs(test);
    write(
        &src,
        "page.wisp",
        "<script>\nlet who = String::from(\"Ada\");\n</script>\n<p>{who}</p>",
    );
    compile_dir_into_with(&src, &out, (Styles::Scoped, dom)).unwrap_or_else(|e| panic!("{e:?}"));
    read(&out.join("wisp/page.rs"))
}

#[test]
fn through_elements_a_plain_hole_checks_for_document() {
    // When
    let code = built_with_hole("dom_hole_elements", DomPath::Elements);

    // Then
    assert!(
        code.contains("TypeId::of::<vapors_elements::Document>()"),
        "{code}; {FIX}"
    );
    assert!(
        code.contains("vapors_elements::__wisp::dom::text_hole::Hole(&who)"),
        "{code}; {FIX}"
    );
}

#[test]
fn below_elements_a_plain_hole_keeps_its_effect_as_document_cannot_be_named() {
    // When
    let code = built_with_hole("dom_hole_below", DomPath::VaporsDom);

    // Then
    assert!(!code.contains("vapors_elements"), "{code}; {FIX}");
    assert!(
        !code.contains("if false"),
        "no dead Document branch:\n{code}; {FIX}"
    );
    assert!(
        !code.contains("text_hole"),
        "no sealed check:\n{code}; {FIX}"
    );
    assert_eq!(
        code.matches("Effect::new").count(),
        1,
        "the hole's one effect:\n{code}; {FIX}"
    );
}

/// The `Document` check's exact text, as a script's string literal.
const CHECK_TEXT: &str =
    "::std::any::TypeId::of::<D>() == ::std::any::TypeId::of::<vapors_elements::Document>()";

#[test]
fn below_elements_a_string_literal_holding_the_document_check_text_is_kept() {
    // Given
    let (src, out) = dirs("dom_literal_below");
    let script =
        format!("<script>\nlet check = \"{CHECK_TEXT}\";\n</script>\n<p>{{check.len()}}</p>");
    write(&src, "page.wisp", &script);

    // When
    compile_dir_into_with(&src, &out, (Styles::Scoped, DomPath::VaporsDom))
        .unwrap_or_else(|e| panic!("{e:?}"));
    let code = read(&out.join("wisp/page.rs"));

    // Then
    assert!(
        code.contains(&format!("\"{CHECK_TEXT}\"")),
        "codegen keeps the author's literal; reproduce: cargo nextest run -p vapors-compiler build_dom_path::below_elements_a_string\n{code}"
    );
}
