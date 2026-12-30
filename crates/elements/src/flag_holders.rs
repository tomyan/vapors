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
            panic!("set_flag: {flag:?} is not a flag the pointer or focus moves ({MOVED:?}); add it to MOVED in flag_holders.rs, or set it where the other states are computed (css_element.rs). Reproduce with the failing test under `cargo nextest run -p vapors-elements`")
        });
        &mut self.held[at]
    }
}

impl Document {
    /// After a compact row is made ordinary: a member the pointer hovers
    /// or presses held no flag while compact (`set_flag_only` skips
    /// reserved ids), so the hover and the press are set again on their
    /// chains when their target is one of `members`, marking what the
    /// flags' rules restyle.
    pub(crate) fn reapply_pointer_flags(&mut self, members: &[NodeId]) {
        let pointer = [
            (States::HOVER, self.pointer.hovered),
            (States::ACTIVE, self.pointer.pressed),
        ];
        for (flag, target) in pointer {
            if target.is_some_and(|node| members.contains(&node)) {
                self.set_flag_chain(flag, target);
            }
        }
    }

    /// Sets `flag` on `target` and its ancestors and clears it on every
    /// other element, marking the document changed when any flag moved.
    /// A target that is not under the root takes none, nor do its
    /// ancestors.
    pub(crate) fn set_flag_chain(&mut self, flag: States, target: Option<NodeId>) {
        let chain = target.map(|node| self.chain(node)).unwrap_or_default();
        // `Document::attached`, without walking the chain a second time
        let attached = chain.last() == Some(&self.root());
        self.set_flag_only(flag, if attached { &chain } else { &[] });
    }

    /// Sets `flag` on `target` alone and clears it on every other element
    /// (`:focus`, which its ancestors do not share). A target that is
    /// not under the root takes none.
    pub(crate) fn set_flag_on(&mut self, flag: States, target: Option<NodeId>) {
        let target = target.filter(|node| self.attached(*node));
        self.set_flag_only(flag, target.as_slice());
    }

    /// Sets `flag` on the elements of `chain`, which is under the root
    /// or empty (the two callers above see to it), and clears it on
    /// every other holder, marking the document changed when any flag
    /// moved.
    fn set_flag_only(&mut self, flag: States, chain: &[NodeId]) {
        let takers: Vec<NodeId> = chain
            .iter()
            .copied()
            // a node-free instance's descendant holds no flag: a rule that
            // would read one refuses its instance when styled
            // (`style/instance_risks.rs`)
            .filter(|node| self.arena.reserved_of(*node, "set_flag").is_none())
            .filter(|node| self.arena.get(*node, "set_flag").element().is_some())
            .collect();
        let held = std::mem::take(self.flags.of(flag));
        for node in held {
            // a removed holder's id is stale, and it is in no document; one
            // moved out from under the root is still an element, and
            // loses the flag here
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

    /// The flag bits and the holder list answer one question: the
    /// elements under the root with `flag` set are `listed`. This walks
    /// every element, the cost the list removes, so it runs in debug
    /// builds only and counts no visit; it goes when the bits are read
    /// from the list.
    #[cfg(debug_assertions)]
    fn assert_flag_held_as_scanned(&self, flag: States, listed: &[NodeId]) {
        let holds = |node: &NodeId| {
            if self.arena.reserved_of(*node, "set_flag").is_some() {
                return false;
            }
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

#[cfg(test)]
#[path = "flag_detached_tests.rs"]
mod detached_tests;
