//! The generated code of a subtree with a template of its own
//! (`instance_subtrees.rs`): a template static named for the subtree,
//! and around the subtree's node-by-node code a hand-over that, when
//! the dom takes instances and every hole's type is sealed, mounts the
//! instance and places its root where the subtree's root would go. The
//! node-by-node code stays, for every other dom.

use super::emit::{Emitter, Place};
use super::instance_emit::{hand_over, recorded_match, template_static};
use crate::CompileError;
use crate::ast::Element;

/// The name the hand-over binds the instance's root to, in a block of
/// its own.
const ROOT: &str = "compact_root";

/// The line that opens a compact subtree's hand-over, by which
/// `allowances.rs` knows the function holds one.
pub(super) const HAND_OVER: &str = "let compact_root = ";

impl Emitter<'_> {
    /// `element`, the root of a subtree with a template of its own:
    /// its node-by-node code, wrapped in the hand-over. The judge and
    /// the node-by-node code must agree on the subtree's elements, which
    /// the template pairs with their keys; a disagreement is a defect
    /// here and stops the build.
    pub(super) fn emit_subtree(
        &mut self,
        element: &Element,
        place: &Place,
    ) -> Result<(), CompileError> {
        let (at, first) = (self.lines_so_far(), self.instance_elements.len());
        self.emit_element_nodes(element, place)?;
        let judged = &self.instance_subtrees[&element.offset];
        let recorded = &self.instance_elements[first..];
        assert!(
            recorded_match(judged, recorded),
            "{}: the subtree at byte {} records {} elements, yet its template judges a different \
             count; the judge (instance_judge.rs) and the node-by-node code disagree. \
             Reproduce: cargo nextest run -p vapors-compiler instance_subtree",
            self.site_name,
            element.offset,
            recorded.len()
        );
        let name = format!("WISP_TEMPLATE_AT{}", element.offset);
        let (line, column) = self.source.position(element.offset);
        let site = format!("{}:{line}:{column}", self.site_name);
        let statics = template_static((&name, &site), judged, recorded);
        let (takes, mount) = hand_over(judged, &name);
        self.keys.push(statics);
        self.wrap_from(
            at,
            |emitter| {
                // an `if`, whose condition's borrow of the dom ends
                // before the mount borrows it mutably
                emitter.line(format!("if {takes} {{"));
                emitter.line(format!("{HAND_OVER}{mount};"));
                emitter.attach(ROOT, place);
                emitter.line("} else {");
            },
            "}",
        );
        Ok(())
    }
}

#[cfg(test)]
#[path = "instance_subtree_emit_tests.rs"]
mod tests;
