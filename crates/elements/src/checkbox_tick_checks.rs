//! A checkbox's tick outside paint. After layout, a checkbox whose tick
//! is a shape (`checkbox_tick_shape.rs`) and that has no checkbox box any
//! more (`display: none` on it or an ancestor, or its `type` changed) has
//! the shape released: paint never visits it, so it would otherwise hold
//! the shape until it leaves the tree. On a page with no shape tick this
//! is one check of an empty map. After paint, a tick the shape cache
//! refuses (past its largest) refuses the update, naming the checkbox,
//! as the atlas's refusal of it did before the shape route (df948235).

use vapors_dom::NodeId;

use crate::document::Document;
use crate::error::ElementError;
use crate::layout::{Key, Placed};

impl Document {
    /// Releases the shape tick of each checkbox `placed` gives no
    /// checkbox box.
    pub(crate) fn release_unplaced_ticks(&self, placed: &Placed) {
        if self.shapes.borrow().ticks.is_empty() {
            return;
        }
        let ticks: Vec<NodeId> = self.shapes.borrow().ticks.iter().copied().collect();
        for node in ticks {
            if !is_checkbox_box(placed, node) {
                self.shapes.borrow_mut().release(node);
            }
        }
    }
}

impl Document {
    /// One refusal per checkbox in `refused`, with its tick's square's
    /// side in device px and the shape cache's reason, which paint did
    /// not draw.
    ///
    /// # Errors
    /// Any checkbox in `refused`.
    pub(crate) fn refuse_undrawn_ticks(
        &self,
        refused: &[crate::paint_refusals::TickRefusal],
    ) -> Result<(), Vec<ElementError>> {
        if refused.is_empty() {
            return Ok(());
        }
        Err(refused
            .iter()
            .map(|(node, side, reason)| {
                let element = crate::check::describe(&self.arena, *node);
                ElementError::Refused(too_large(&element, *side, reason))
            })
            .collect())
    }
}

fn too_large(element: &str, side: f32, reason: &str) -> String {
    format!(
        "{element}: its checked tick, in a square of {side} device px, is not drawn; the shape \
         cache refuses it, saying \"{reason}\"; paint refuses the update rather than draw it; \
         fix: for a checkbox, drawing it smaller means a smaller box or a lower device scale \
         (a checkbox has no image form); reproduce: `cargo test -p vapors-elements --test tests \
         checkbox_tick_limit`"
    )
}

/// Whether `placed` gives `node` a box that is a checkbox's.
fn is_checkbox_box(placed: &Placed, node: NodeId) -> bool {
    let slot = placed.slots.of(Key::Element(node));
    slot.and_then(|slot| placed.boxes.get(slot))
        .is_some_and(|layout_box| layout_box.checked().is_some())
}
