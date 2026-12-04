//! Which elements hold each flag the pointer or focus moves, so a
//! change visits those and the elements that take the flag, not the
//! document (docs/plans/flag-holders.md). Nothing else writes these
//! flags.

use vapors_css::tree::States;
use vapors_dom::NodeId;

use crate::document::Document;
use crate::node::Kind;

/// The flags the pointer and focus move.
const MOVED: [States; 5] = [
    States::HOVER,
    States::ACTIVE,
    States::FOCUS,
    States::FOCUS_VISIBLE,
    States::FOCUS_WITHIN,
];

/// The elements holding each of [`MOVED`]'s flags, in its order.
#[derive(Default)]
pub(crate) struct FlagHolders {
    /// One chain at most per flag. A holder removed since stays listed,
    /// its id stale, until its flag next moves.
    held: [Vec<NodeId>; 5],
    /// The elements flag changes read or wrote, which the tests take.
    visits: usize,
}

impl FlagHolders {
    /// The elements listed as holding `flag`.
    fn of(&mut self, flag: States) -> &mut Vec<NodeId> {
        let at = MOVED.iter().position(|moved| *moved == flag);
        let at = at.unwrap_or_else(|| {
            panic!("set_flag: {flag:?} is not a flag the pointer or focus moves ({MOVED:?}); add it to MOVED in flag_holders.rs, or set it where the other states are computed (css_element.rs)")
        });
        &mut self.held[at]
    }
}

impl Document {
    /// Sets `flag` on the elements of `chain` and clears it on every
    /// other, marking the document changed when any flag moved. The
    /// callers give a chain that is under the root, or none.
    pub(crate) fn set_flag_only(&mut self, flag: States, chain: &[NodeId]) {
        let takers: Vec<NodeId> = chain
            .iter()
            .copied()
            .filter(|node| self.arena.get(*node, "set_flag").element().is_some())
            .collect();
        let held = std::mem::take(self.flags.of(flag));
        for node in held {
            // a removed holder's id is stale, and it is in no document
            if !takers.contains(&node) && self.arena.contains(node) {
                self.put_flag(node, flag, false);
            }
        }
        for node in &takers {
            self.put_flag(*node, flag, true);
        }
        #[cfg(debug_assertions)]
        self.assert_flag_held_as_scanned(flag, &takers);
        *self.flags.of(flag) = takers;
    }

    /// `flag` on `node`, or off it; marked where that changed it.
    fn put_flag(&mut self, node: NodeId, flag: States, on: bool) {
        self.flags.visits += 1;
        let Kind::Element(element) = &mut self.arena.get_mut(node, "set_flag").kind else {
            return;
        };
        if element.states.contains(flag) == on {
            return;
        }
        element.states = if on {
            element.states.union(flag)
        } else {
            element.states.without(flag)
        };
        self.note_change();
        self.mark_flag(node, flag);
    }

    /// Whether `node` is in the document and under its root: only such
    /// an element takes a flag.
    pub(crate) fn under_root(&self, node: NodeId) -> bool {
        self.arena.contains(node) && self.chain(node).last() == Some(&self.root())
    }

    /// The flag bits and the holder list answer one question: the
    /// elements under the root with `flag` set are `listed`. This walks
    /// every element, the cost the list removes, so it runs in debug
    /// builds only and counts no visit; it goes when the bits are read
    /// from the list.
    #[cfg(debug_assertions)]
    fn assert_flag_held_as_scanned(&self, flag: States, listed: &[NodeId]) {
        let holds = |node: &NodeId| {
            let element = self.arena.get(*node, "set_flag").element();
            element.is_some_and(|element| element.states.contains(flag))
        };
        let mut scanned: Vec<NodeId> = self.elements().into_iter().filter(holds).collect();
        let mut listed = listed.to_vec();
        scanned.sort_unstable();
        listed.sort_unstable();
        assert_eq!(
            scanned, listed,
            "set_flag: the elements holding {flag:?} (left) are not the listed holders (right); something set or cleared the flag outside flag_holders.rs, or a holder was dropped from the list while it kept the flag. Reproduce with the failing test under `cargo nextest run -p vapors-elements`"
        );
    }
}

#[cfg(test)]
#[path = "flag_holders_tests.rs"]
mod tests;
