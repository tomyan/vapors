//! How generated code reaches `vapors-dom`.

use crate::codegen::known_dom::KNOWN_DOM;

/// The path generated code names the dom crate by. Generated code is
/// written against [`DomPath::Elements`]; the other is a rewrite of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DomPath {
    /// `vapors_elements::__wisp::dom`: the crate needs `vapors-elements`
    /// and not `vapors-dom`. What every page's crate uses.
    #[default]
    Elements,
    /// `vapors_dom`: for a crate below `vapors-elements` (the layers
    /// rule forbids `crates/components` depending on it), which depends
    /// on `vapors-dom` itself.
    VaporsDom,
}

/// What generated code names the dom by, before any rewrite.
const DEFAULT: &str = "vapors_elements::__wisp::dom";

impl DomPath {
    /// `code` naming the dom this way, with a comment under its first
    /// line saying which way.
    pub(crate) fn apply(self, code: &str) -> String {
        let (path, why) = match self {
            Self::Elements => (
                DEFAULT,
                "through vapors-elements (the crate needs no vapors-dom)",
            ),
            Self::VaporsDom => ("vapors_dom", "as vapors_dom (compile_dir_below_elements)"),
        };
        let code = code.replace(DEFAULT, path);
        // below vapors-elements `Document` cannot be named, so no `D` is
        // known and every binding keeps its effect (`known_dom`)
        let code = match self {
            Self::Elements => code,
            Self::VaporsDom => without_known_dom(&code),
        };
        match code.split_once('\n') {
            Some((first, rest)) => format!("{first}\n// The dom is named {why}.\n{rest}"),
            None => code,
        }
    }
}

/// `code` with every `Document` check made `false`. A check the rewrite
/// missed would name `vapors_elements`, which a crate below it cannot
/// build: refused here, naming the fix, rather than left to rustc. It
/// looks for the check's right-hand side, `KNOWN_DOM`'s `TypeId` of
/// `Document`, a path the formatter keeps whole, so a string literal
/// naming `vapors_elements::Document` alone does not trip it.
fn without_known_dom(code: &str) -> String {
    let code = replace_spaced(code, KNOWN_DOM, "false");
    assert!(
        !code.contains(known_dom_operand()),
        "a `Document` check (`known_dom::KNOWN_DOM`) is left in code compiled below vapors-elements: the formatter split it in a way `replace_spaced` does not match; fix `replace_spaced` in crates/compiler/src/build/dom_path.rs. Reproduce: cargo nextest run -p vapors-compiler build_dom_path\n{code}"
    );
    code
}

/// `KNOWN_DOM`'s right-hand side, the `TypeId` of `Document`.
fn known_dom_operand() -> &'static str {
    let (_, operand) = KNOWN_DOM
        .rsplit_once("== ")
        .expect("known_dom::KNOWN_DOM is `<TypeId of D> == <TypeId of Document>`; update known_dom_operand in crates/compiler/src/build/dom_path.rs with it");
    operand
}

/// `code` with each occurrence of `pattern`'s tokens replaced by `with`,
/// whatever whitespace the formatter put between them (it wraps a long
/// condition at `==`). A token never contains whitespace itself.
fn replace_spaced(code: &str, pattern: &str, with: &str) -> String {
    let tokens: Vec<&str> = pattern.split_whitespace().collect();
    let mut out = String::with_capacity(code.len());
    let mut rest = code;
    while let Some(start) = rest.find(tokens[0]) {
        out.push_str(&rest[..start]);
        let (pushed, advance) = spaced_end(&rest[start..], &tokens)
            .map_or((tokens[0], tokens[0].len()), |end| (with, end));
        out.push_str(pushed);
        rest = &rest[start + advance..];
    }
    out.push_str(rest);
    out
}

/// The length of `tokens` at the start of `text`, separated by any
/// whitespace, or `None` when they are not there.
fn spaced_end(text: &str, tokens: &[&str]) -> Option<usize> {
    let mut at = 0;
    for (i, token) in tokens.iter().enumerate() {
        if i > 0 {
            at = text.len() - text[at..].trim_start().len();
        }
        text[at..].starts_with(token).then_some(())?;
        at += token.len();
    }
    Some(at)
}
