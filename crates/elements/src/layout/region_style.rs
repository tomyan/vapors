//! The region guard's answers from a used style and a built box: one
//! answer for the record check (`region_guard.rs`, over placed boxes)
//! and for the build guard (`region_build.rs`, over a scratch build).

use vapors_dom::NodeId;

use super::Refused;
use crate::layout::layout_box::LayoutBox;
use crate::stacking::stacking_of_style;
use crate::style::Used;

/// `Ok` when a root styled `used` neither clips nor scrolls its
/// members, which would shape their hits and move them with its scroll.
pub(crate) fn root_style(root: NodeId, used: &Used) -> Result<(), Refused> {
    if stacking_of_style(used).scrolls || clips(used) {
        return Err(Refused::Clips(root));
    }
    Ok(())
}

/// `Ok` when the part of a root styled `used` can hold its members' hits
/// beside its own, as region paint puts them (`region_paint.rs`): not
/// when the root has a rounded corner, since a part with a rounded
/// border box holds its element's hit alone (`kept_hits_query.rs`
/// `in_own_shape` panics otherwise). The record check's composed hits
/// (`kept_hits_region.rs`, tests only) shape a rounded root themselves
/// and do not ask this.
pub(crate) fn root_part(root: NodeId, used: &Used) -> Result<(), Refused> {
    if used.decoration.radii.iter().any(|&radius| radius > 0.0) {
        return Err(Refused::Rounded(root));
    }
    Ok(())
}

/// `Ok` when a member styled `used`, its box `own` when it has one,
/// needs no box state of its own: no stacking context or layer, no
/// content a box-content painter draws, no clip, no outline or shadow.
/// Rounded corners are admitted here: region paint draws the member's
/// fill with them and notes its shape for its hit (`region_paint.rs`);
/// the guards then hold a root with a rounded member to the row
/// program's form ([`rounded`]).
pub(crate) fn member(node: NodeId, used: &Used, own: Option<&LayoutBox>) -> Result<(), Refused> {
    let stacking = stacking_of_style(used);
    if stacking.roots_context() {
        return Err(Refused::Stacking(node));
    }
    if stacking.auto_layer() {
        return Err(Refused::Layer(node));
    }
    if own.is_some_and(|own| own.extras.is_some()) {
        return Err(Refused::Painter(node));
    }
    if stacking.scrolls || clips(used) {
        return Err(Refused::Clips(node));
    }
    decoration(node, used)
}

/// `Ok` when a node-free instance's template element styled `used` may
/// be painted from the record in tree order after its root (E712 proof
/// mode): no stacking context, clip, outline or box-content painter. An
/// auto-z positioned element is admitted under a positioned root, whose
/// positioned descendants CSS paints in tree order after it; the
/// proof's scene test holds the order to the node-by-node mount's.
pub(crate) fn template_member(
    (node, root_positioned): (NodeId, bool),
    used: &Used,
    own: Option<&LayoutBox>,
) -> Result<(), Refused> {
    let stacking = stacking_of_style(used);
    if stacking.roots_context() {
        return Err(Refused::Stacking(node));
    }
    if stacking.auto_layer() && !root_positioned {
        return Err(Refused::Layer(node));
    }
    if own.is_some_and(|own| own.extras.is_some()) {
        return Err(Refused::Painter(node));
    }
    if stacking.scrolls || clips(used) {
        return Err(Refused::Clips(node));
    }
    if used.decoration.outline.is_some() {
        return Err(Refused::Outline(node));
    }
    Ok(())
}

/// The answer of [`node_free_verdict`] when it does not refuse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Every displayed template element, and the root, may stand compact.
    Admitted,
    /// The root, or a displayed template element, has no used style yet,
    /// so the row cannot be judged (E6).
    Unstyled,
}

/// Whether the compact instance at `root`, its root styled `root_used`,
/// may stand compact: the root neither clips nor scrolls (E3) nor has a
/// rounded corner (E4), and each displayed template element passes
/// [`template_member`] (E5) and is not inline (E7). One answer for the
/// style pass and for layout, so the two cannot disagree (N1 M1).
/// Members under a `display: none` element are not judged, as layout
/// builds no box for them (M2). Walks the template without allocating.
pub(crate) fn node_free_verdict(
    root: NodeId,
    root_used: Option<&Used>,
    instance: &crate::dom_keyed::instance::Instance,
) -> Result<Verdict, Refused> {
    let Some(used) = root_used else {
        return Ok(Verdict::Unstyled);
    };
    root_style(root, used)?;
    root_part(root, used)?;
    members_verdict((root, auto_layer(used)), instance, 0)
}

/// [`node_free_verdict`] over the displayed elements under template node
/// `parent`, depth first.
fn members_verdict(
    (root, positioned): (NodeId, bool),
    instance: &crate::dom_keyed::instance::Instance,
    parent: u16,
) -> Result<Verdict, Refused> {
    use vapors_dom::instance::TemplateKind;
    for child in instance.child_indices(parent) {
        if !matches!(
            instance.template.nodes[usize::from(child)].kind,
            TemplateKind::Element(_)
        ) {
            continue;
        }
        let Some(used) = instance
            .styles()
            .and_then(|styles| styles.used(usize::from(child)))
        else {
            return Ok(Verdict::Unstyled);
        };
        if used.layout.display == taffy::Display::None {
            continue;
        }
        if used.inline {
            return Err(Refused::Inline(root));
        }
        template_member((root, positioned), used, None)?;
        if members_verdict((root, positioned), instance, child)? == Verdict::Unstyled {
            return Ok(Verdict::Unstyled);
        }
    }
    Ok(Verdict::Admitted)
}

/// Whether a member styled `used` has a rounded corner. A root holding
/// such a member stands only as a row of the row program's items
/// (`region_row_form.rs`); in any other form it keeps ordinary boxes, as
/// every root with a rounded member did before they were admitted
/// (lead E752). The form is read from styles alone, so standing in it
/// does not mean the row program answers the root: an ask outside the
/// program's, or a centred text measured wider than its box, is
/// answered by the nested evaluator with the rounded member in it.
pub(crate) fn rounded(used: &Used) -> bool {
    used.decoration.radii.iter().any(|&radius| radius > 0.0)
}

/// Whether `used` is positioned with no stacking context of its own.
pub(crate) fn auto_layer(used: &Used) -> bool {
    stacking_of_style(used).auto_layer()
}

/// Whether `used` clips its content.
fn clips(used: &Used) -> bool {
    let overflow = used.layout.overflow;
    overflow.x != taffy::Overflow::Visible || overflow.y != taffy::Overflow::Visible
}

/// The decoration a member's own box must draw: an outline, shadows.
fn decoration(node: NodeId, used: &Used) -> Result<(), Refused> {
    let decoration = &used.decoration;
    if decoration.outline.is_some() {
        return Err(Refused::Outline(node));
    }
    if !decoration.shadows.is_empty() {
        return Err(Refused::Shadow(node));
    }
    Ok(())
}
