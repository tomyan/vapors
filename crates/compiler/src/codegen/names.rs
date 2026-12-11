//! Names a `.wisp` may not bind: the generated code's own parameters
//! and locals, and raw identifiers. Refusing them at the name's
//! position replaces a silent shadowing, or a compile error in `OUT_DIR`,
//! with a message in the `.wisp`.

use std::collections::HashSet;

use syn::visit::Visit;

use crate::CompileError;
use crate::source::Source;

/// Names the generated code always uses, and what for.
const RESERVED: &[(&str, &str)] = &[
    ("dom", "the Dom handle every generated call goes through"),
    ("parent", "the node the component or a block builds into"),
    ("before", "the node the component or a block builds before"),
    ("props", "the props struct mount_before receives"),
    ("owner", "the owner of the component's signals and effects"),
    ("roots", "the component's top-level nodes"),
    ("event", "the event a bind: listener receives"),
    (
        "snippet_args",
        "the arguments a snippet reads its parameters from",
    ),
];

/// Whether the generated code always binds `name` (`RESERVED`).
pub(crate) fn is_reserved(name: &str) -> bool {
    reserved_use(name).is_some()
}

/// What the generated code uses `name` for, when it is `RESERVED`.
fn reserved_use(name: &str) -> Option<&'static str> {
    RESERVED
        .iter()
        .find(|(reserved, _)| *reserved == name)
        .map(|(_, use_)| *use_)
}

/// Every name a pattern binds, in order.
pub(crate) fn bound_names(pat: &syn::Pat) -> Vec<String> {
    struct Names(Vec<String>);
    impl<'ast> Visit<'ast> for Names {
        fn visit_pat_ident(&mut self, pat: &'ast syn::PatIdent) {
            self.0.push(pat.ident.to_string());
            syn::visit::visit_pat_ident(self, pat);
        }
    }
    let mut names = Names(Vec::new());
    names.visit_pat(pat);
    names.0
}

/// Refuses a raw identifier or a reserved name bound at `offset`.
pub(crate) fn check_declared(
    source: &Source,
    name: &str,
    offset: usize,
) -> Result<(), CompileError> {
    if name.starts_with("r#") {
        return Err(source.error(
            offset,
            format!("`{name}` is a raw identifier, which a .wisp does not support: rename it to a plain name"),
        ));
    }
    match reserved_use(name) {
        Some(use_) => Err(source.error(
            offset,
            format!("`{name}` is a name the generated code uses for {use_}: rename it"),
        )),
        None => Ok(()),
    }
}

/// Refuses a declared name that the generated code also gave a node.
pub(crate) fn check_generated(
    source: &Source,
    declared: &[(String, usize)],
    generated: &HashSet<String>,
) -> Result<(), CompileError> {
    for (name, offset) in declared {
        if generated.contains(name) {
            return Err(source.error(
                *offset,
                format!("`{name}` is the name the generated code gives a node of this template: rename it"),
            ));
        }
    }
    Ok(())
}

/// `stem` as the start of a Rust name: each character outside
/// `[A-Za-z0-9_]` (a tag's hyphen, a namespace's colon) made `_`.
pub(crate) fn rust_stem(stem: &str) -> String {
    let rust = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
    stem.chars().map(rust).collect()
}

#[cfg(test)]
mod tests {
    use super::rust_stem;

    #[test]
    fn every_character_outside_a_rust_name_becomes_an_underscore() {
        // Given
        let stems = [
            ("gpu-surface", "gpu_surface"),
            ("a:b", "a_b"),
            ("x.y", "x_y"),
            ("é", "_"),
            ("h1_x", "h1_x"),
        ];

        // When
        let made: Vec<String> = stems.iter().map(|(stem, _)| rust_stem(stem)).collect();

        // Then
        let wanted: Vec<&str> = stems.iter().map(|(_, rust)| *rust).collect();
        assert_eq!(made, wanted);
    }
}
