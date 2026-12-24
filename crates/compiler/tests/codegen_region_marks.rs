//! A region root the styles analysis finds is created, then hinted with
//! `__hint_region_root`; nothing else is (E559 P2 slice 2).

use crate::common_build as build;

use build::{dirs, read, write};
use vapors_compiler::build::{Styles, compile_dir_into_styled};

/// The generated code of `card.wisp` holding `text`, built beside a
/// second component so that the crate's other sheets are known.
fn built(name: &str, text: &str) -> String {
    let (src, out) = dirs(name);
    write(&src, "card.wisp", text);
    write(
        &src,
        "other.wisp",
        "<style>.x { color: red; }</style><div class=\"x\"></div>",
    );
    compile_dir_into_styled(&src, &out, Styles::Scoped).unwrap_or_else(|errs| panic!("{errs:?}"));
    read(&out.join("wisp/card.rs"))
}

#[test]
fn only_the_marked_root_is_hinted_after_it_is_created() {
    // When: the outer div is the largest eligible subtree
    let code = built(
        "region_hint",
        "<style>.a { padding: 1px; }</style>\n<div class=\"a\"><div class=\"a\"><div></div></div></div>",
    );

    // Then
    let create = "let div0 = dom.borrow_mut().create_keyed_element(&KEY_DIV0);";
    let hint = "dom.borrow_mut().__hint_region_root(div0);";
    let (at_create, at_hint) = (code.find(create), code.find(hint));
    assert!(at_create.is_some() && at_hint > at_create, "{code}");
    assert_eq!(code.matches("__hint_region_root(").count(), 1, "{code}");
}

#[test]
fn a_refused_subtree_is_not_hinted() {
    // When: the child is rounded
    let code = built(
        "region_no_hint",
        "<style>.r { border-radius: 2px; }</style>\n<div><div class=\"r\"></div></div>",
    );

    // Then
    assert!(!code.contains("__hint_region_root("), "{code}");
}
