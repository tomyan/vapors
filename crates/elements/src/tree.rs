//! Linking nodes: placing a child, detaching it, walking children.
//! Every check that the generated code called the tree correctly is
//! here, and each failure panics naming the call and the ids.

use vapors_dom::NodeId;

use crate::arena::Arena;
use crate::node::Kind;

impl Arena {
    /// Places `child` in `parent` before `before` (last when `None`),
    /// detaching it first if it is placed somewhere already.
    pub(crate) fn place(
        &mut self,
        call: &str,
        parent: NodeId,
        child: NodeId,
        before: Option<NodeId>,
    ) {
        self.check_can_hold(call, parent, child, before);
        if before == Some(child) {
            return; // inserting a node before itself leaves it where it is, as in the DOM
        }
        self.detach(child);
        let previous = match before {
            Some(before) => self.get(before, call).previous,
            None => self.get(parent, call).last_child,
        };
        self.link(parent, child, previous, before);
    }

    fn link(
        &mut self,
        parent: NodeId,
        child: NodeId,
        previous: Option<NodeId>,
        next: Option<NodeId>,
    ) {
        let node = self.get_mut(child, "link");
        node.parent = Some(parent);
        node.previous = previous;
        node.next = next;
        match previous {
            Some(previous) => self.get_mut(previous, "link").next = Some(child),
            None => self.get_mut(parent, "link").first_child = Some(child),
        }
        match next {
            Some(next) => self.get_mut(next, "link").previous = Some(child),
            None => self.get_mut(parent, "link").last_child = Some(child),
        }
    }

    /// Unlinks `node` from its parent and siblings; its subtree stays
    /// attached to it.
    pub(crate) fn detach(&mut self, node: NodeId) {
        let (parent, previous, next) = {
            let n = self.get(node, "detach");
            (n.parent, n.previous, n.next)
        };
        let Some(parent) = parent else { return };
        match previous {
            Some(previous) => self.get_mut(previous, "detach").next = next,
            None => self.get_mut(parent, "detach").first_child = next,
        }
        match next {
            Some(next) => self.get_mut(next, "detach").previous = previous,
            None => self.get_mut(parent, "detach").last_child = previous,
        }
        let n = self.get_mut(node, "detach");
        (n.parent, n.previous, n.next) = (None, None, None);
    }

    /// Frees `node` and every descendant, each node after its children
    /// and the children in order: the order the freed slots are taken
    /// again in, so the ids later nodes get, follows it.
    pub(crate) fn free_subtree(&mut self, node: NodeId) {
        // The arena's two walk lists, not new ones. Popping a stack the
        // children were pushed on in order visits each node before its
        // children and the children last first: the freeing order,
        // backwards.
        let mut backwards = self.walk.take();
        let mut stack = self.stack.take();
        stack.push(node);
        while let Some(at) = stack.pop() {
            backwards.push(at);
            stack.extend(self.each_child(at));
        }
        for &at in backwards.iter().rev() {
            self.free(at);
        }
        self.walk.put_back(backwards);
        self.stack.put_back(stack);
    }

    /// Every node under `root`, root first, in document order, in the
    /// arena's walk list; give it back with [`Arena::put_back_walk`], so
    /// the next walk makes no list.
    pub(crate) fn walk_under(&mut self, root: NodeId) -> Vec<NodeId> {
        let mut list = self.walk.take();
        list.extend(self.each_under(root));
        list
    }

    /// Keeps the list `walk_under` gave for the next walk.
    pub(crate) fn put_back_walk(&mut self, list: Vec<NodeId>) {
        self.walk.put_back(list);
    }

    /// The children of `node`, in order, without collecting them.
    pub(crate) fn each_child(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        let first = self.get(node, "each_child").first_child;
        std::iter::successors(first, |&child| self.get(child, "each_child").next)
    }

    /// The children of `node`, last first, without collecting them: what
    /// the subtree walks pushed on their stacks before `each_under`, kept
    /// for the tests that hold `each_under` to that walk's order.
    #[cfg(test)]
    pub(crate) fn each_child_reversed(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        let last = self.get(node, "each_child_reversed").last_child;
        std::iter::successors(last, |&child| {
            self.get(child, "each_child_reversed").previous
        })
    }

    /// `root` and every node under it, root first, in document order,
    /// without collecting them: walked along the links (first child,
    /// else next sibling, else up to an ancestor's next sibling), and
    /// ended at `root` whatever follows it.
    pub(crate) fn each_under(&self, root: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        std::iter::successors(Some(root), move |&node| self.next_under(root, node))
    }

    /// The node after `node` in the walk of `root`'s subtree.
    fn next_under(&self, root: NodeId, node: NodeId) -> Option<NodeId> {
        if let Some(child) = self.get(node, "each_under").first_child {
            return Some(child);
        }
        let mut at = node;
        while at != root {
            let entry = self.get(at, "each_under");
            if let Some(next) = entry.next {
                return Some(next);
            }
            at = entry.parent?;
        }
        None
    }

    /// The elements among `each_under(root)`.
    pub(crate) fn each_element_under(&self, root: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.each_under(root)
            .filter(|&node| self.get(node, "each_element_under").element().is_some())
    }

    /// The children of `node`, in order.
    pub(crate) fn children(&self, node: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut next = self.get(node, "children").first_child;
        while let Some(child) = next {
            out.push(child);
            next = self.get(child, "children").next;
        }
        out
    }

    fn check_can_hold(&self, call: &str, parent: NodeId, child: NodeId, before: Option<NodeId>) {
        if let Kind::Text(text) = &self.get(parent, call).kind {
            panic!(
                "{call}: parent {parent:?} is a text node ({text:?}); only elements hold children"
            );
        }
        self.get(child, call);
        if let Some(before) = before {
            let actual = self.get(before, call).parent;
            assert_eq!(
                actual,
                Some(parent),
                "{call}: `before` {before:?} is a child of {actual:?}, not of the parent {parent:?}"
            );
        }
        self.check_not_ancestor(call, parent, child);
    }

    fn check_not_ancestor(&self, call: &str, parent: NodeId, child: NodeId) {
        let mut current = Some(parent);
        while let Some(node) = current {
            assert_ne!(
                node, child,
                "{call}: placing {child:?} inside {parent:?} would make a cycle; {child:?} is {parent:?} or one of its ancestors"
            );
            current = self.get(node, call).parent;
        }
    }
}

#[cfg(test)]
#[path = "tree_free_tests.rs"]
mod free_tests;

#[cfg(test)]
#[path = "tree_under_tests.rs"]
mod under_tests;
