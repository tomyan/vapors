//! Whether a component compiles to one shared template plus one record
//! per instance (E712), and the record's slots: a single root element
//! whose whole subtree is plain elements and text, each value a bare
//! name. Anything else keeps today's code, with the first refusal's
//! reason. Codegen then checks that no name reads as a signal here and
//! rustc that each name's type is sealed (`instance_emit.rs`).

use crate::ast::Document;

/// One value an instance's record holds, at its template node (nodes
/// numbered in creation order, the root 0, text parts their own nodes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    /// A `{name}` text hole.
    Text { node: usize, name: String },
    /// A `style:property={name}` binding.
    Bound {
        node: usize,
        property: String,
        name: String,
    },
    /// A `class:name={name}` toggle.
    Toggle {
        node: usize,
        class: String,
        name: String,
    },
}

/// Why a template is not instanceable, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refusal {
    pub(crate) reason: &'static str,
    pub(crate) offset: usize,
}

/// The record's slots of an instanceable `template`, or why it is not.
pub(crate) fn judge(template: &Document) -> Result<Vec<Slot>, Refusal> {
    let _ = template;
    Err(Refusal {
        reason: "unimplemented",
        offset: 0,
    })
}

#[cfg(test)]
#[path = "instance_judge_tests.rs"]
mod tests;
