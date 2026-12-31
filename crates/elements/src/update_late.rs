//! The release path of a compact row refused by layout after the style
//! pass admitted it (`layout/region_build.rs` `refuse_late`). Both ask
//! the same verdict of the same styles, so no page is known to reach
//! this, and debug builds panic before it; a test injects one
//! (`instance_late_refusal_tests.rs`). The update is refused before
//! layout, so nothing is painted: no frame shows a row without its
//! members. Each row is made ordinary for the next update, which
//! succeeds, and counted (`late_refusals`).

use vapors_dom::NodeId;

use crate::ElementError;
use crate::document::Document;

impl Document {
    /// Refuses the update when its box build met compact roots refused
    /// late (`refused`), each made ordinary and counted.
    ///
    /// # Errors
    /// One per root, naming it, why it was refused and the reproducing
    /// command.
    pub(crate) fn refuse_late(
        &mut self,
        refused: &[(NodeId, String)],
    ) -> Result<(), Vec<ElementError>> {
        if refused.is_empty() {
            return Ok(());
        }
        // the update took the last paint before the box build
        // (`update.rs`), so none is left to drop; the layout that would
        // take the build's guard builds does not run
        self.boxes.guard_built.clear();
        let errors = refused
            .iter()
            .map(|(root, why)| self.late_error(*root, why))
            .collect();
        Err(errors)
    }

    fn late_error(&mut self, root: NodeId, why: &str) -> ElementError {
        self.materialise_late(root);
        ElementError::Refused(format!(
            "the compact row at {root:?} was refused late, by layout after the style pass admitted it ({why}); \
             it is ordinary from the next update. The two ask one verdict (layout/region_style.rs \
             node_free_verdict): report this; reproduce: cargo nextest run -p vapors-elements \
             instance::late_refusal_tests"
        ))
    }
}
