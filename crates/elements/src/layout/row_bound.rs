//! How far above and below its own border box a row's descendants can
//! reach, boxes and text ink, from resolved styles, the tree and font
//! tables: no box is built and no text is shaped. Vertical only. Every
//! number is a resolved length or a text fact
//! (`vapors_text::TextBounder`); a subtree outside the form
//! (`row_bound_form.rs`) is refused with the reason, and its caller
//! builds its boxes.

use taffy::{Display, Position};
use vapors_dom::NodeId;
use vapors_text::{FontBundle, TextBounder};

use crate::arena::Arena;
use crate::dom_keyed::instance::Instance;
use crate::layout::Collector;
use crate::node::Kind;
use crate::style::{Used, UsedMap};
use vapors_dom::instance::{TemplateElement, TemplateKind};

#[path = "row_bound_edges.rs"]
mod edges;
#[path = "row_bound_form.rs"]
mod form;
#[path = "row_bound_placed.rs"]
mod placed;
#[path = "row_bound_shape.rs"]
mod shape;

use edges::own_edges;
pub(crate) use edges::{fixed_height, margins, top_edge};
pub(crate) use form::no_inset;
use shape::{Content, Height, Own, Reach, Shape};

/// Why a row has no bound.
pub(crate) type Refused = &'static str;

/// An element the bound reads: a node of the arena, or a node-free
/// instance's template element by index, whose box the node-by-node
/// mount would make a node's (`boxes_instance.rs`).
#[derive(Clone, Copy)]
pub(super) enum At<'a> {
    Node(NodeId),
    /// The instance, the element's template index, and the element.
    Member(&'a Instance, u16, &'a TemplateElement),
}

/// A row's bound, CSS pixels from its border box's top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RowBound {
    /// The row's border box height, from its style.
    pub(crate) height: f32,
    /// The top and bottom its descendants' border boxes stay within.
    pub(crate) boxes: [f32; 2],
    /// The top and bottom their boxes and text ink stay within.
    pub(crate) ink: [f32; 2],
}

/// What a bound is read from; `texts` keeps each text's facts from row
/// to row.
pub(crate) struct Bounder<'a> {
    pub(crate) arena: &'a Arena,
    pub(crate) used: &'a UsedMap,
    pub(crate) bundle: &'a FontBundle,
    pub(crate) scale: f32,
    pub(crate) texts: &'a mut TextBounder,
}

impl<'a> Bounder<'a> {
    /// The bound of `row`'s descendants.
    pub(crate) fn row(&mut self, row: NodeId) -> Result<RowBound, Refused> {
        let used = self.used_of(row)?;
        if used.layout.display == Display::None {
            return Err("a row with no box");
        }
        let shape = self.element(At::Node(row), used, None, true)?;
        let Height::Exact(height) = shape.height else {
            return Err("a row whose height is not definite");
        };
        let reach = shape.reach;
        Ok(RowBound {
            height,
            boxes: [-reach.box_above, height + reach.box_below],
            ink: [-reach.ink_above, height + reach.ink_below],
        })
    }

    fn used_of(&self, node: NodeId) -> Result<&'a Used, Refused> {
        self.used
            .get(&node)
            .map(std::convert::AsRef::as_ref)
            .ok_or("an element with no used style")
    }

    /// The shape of `node`'s box, `forced` its border box height when
    /// its parent sets it (a stretched flex item, an absolute box
    /// between `top` and `bottom`).
    fn element(
        &mut self,
        at: At<'a>,
        used: &'a Used,
        forced: Option<f32>,
        row: bool,
    ) -> Result<Shape, Refused> {
        // the node-free question asked of the lookup `in_form` makes
        let members = match at {
            At::Node(node) => form::in_form(self.arena, node, used, row)?.map(|i| (i, 0)),
            At::Member(instance, index, element) => {
                form::member_in_form(element, used)?;
                Some((instance, index))
            }
        };
        let style = &*used.layout;
        if edges::has_calc(style) {
            return Err("a calc() length");
        }
        let mut own = own_edges(style)?;
        own.height = forced.or(own.height);
        let mut content = Content {
            flex: style.display == Display::Flex,
            reach: Reach::default(),
            stacked: own.top,
            most: 0.0,
        };
        match (members, at) {
            (Some((instance, parent)), _) => {
                self.members(instance, parent, used, &own, &mut content)?;
            }
            (None, At::Node(node)) => self.children(node, used, &own, &mut content)?,
            (None, At::Member(..)) => unreachable!("a member reads its template's children"),
        }
        let height = match own.height {
            Some(height) => Height::Exact(height),
            None => Height::AtMost(own.top + own.bottom + content.most),
        };
        let reach = content.reach;
        Ok(Shape { height, reach })
    }

    /// Adds `node`'s in-flow children, in order, and the reach past
    /// `node`'s box of each absolute child, to `content`.
    fn children(
        &mut self,
        node: NodeId,
        used: &'a Used,
        own: &Own,
        content: &mut Content,
    ) -> Result<(), Refused> {
        let style = &*used.layout;
        let mut run = Collector::new(used.text, used.visible);
        for child in self.arena.each_child(node) {
            let element = match &self.arena.get(child, "row_bound").kind {
                Kind::Text(text) => {
                    run.push_text(text);
                    continue;
                }
                Kind::Element(element) => element,
            };
            if crate::tags::is_scene_anchor(&element.tag) {
                return Err("a scene anchor");
            }
            let child_used = self.used_of(child)?;
            if child_used.layout.display == Display::None {
                continue;
            }
            // the node path's loop as it was before node-free members
            let ended = std::mem::replace(&mut run, Collector::new(used.text, used.visible));
            if let Some(text) = self.text(ended, used)? {
                content.add(own, &text);
            }
            if child_used.layout.position == Position::Absolute {
                let reach = self.absolute(At::Node(child), child_used, style, own)?;
                content.reach.join(reach);
            } else {
                let flow = self.flow(At::Node(child), child_used, style, own)?;
                content.add(own, &flow);
            }
        }
        self.ended(run, used, own, content)
    }

    /// Adds the template children of `parent`, a node-free instance's
    /// root (0) or member, as `children` adds a node's: the members are
    /// no children in the arena (`instance.rs`).
    fn members(
        &mut self,
        instance: &'a Instance,
        parent: u16,
        used: &'a Used,
        own: &Own,
        content: &mut Content,
    ) -> Result<(), Refused> {
        let mut run = Collector::new(used.text, used.visible);
        for index in instance.child_indices(parent) {
            match &instance.template().nodes[usize::from(index)].kind {
                TemplateKind::Literal(text) => run.push_text(text),
                TemplateKind::Hole(slot) => run.push_text(instance.record().text(*slot)),
                TemplateKind::Element(element) => {
                    if crate::tags::is_scene_anchor(element.key.tag) {
                        return Err("a scene anchor");
                    }
                    let child_used =
                        (instance.styles()).and_then(|styles| styles.used(usize::from(index)));
                    let child_used: &'a Used =
                        child_used.ok_or("a node-free member with no used style")?;
                    if child_used.layout.display == Display::None {
                        continue;
                    }
                    let ended =
                        std::mem::replace(&mut run, Collector::new(used.text, used.visible));
                    let at = At::Member(instance, index, element);
                    self.child(ended, at, (used, child_used), own, content)?;
                }
            }
        }
        self.ended(run, used, own, content)
    }

    /// Adds the text run `ended` before an element child `at`, and the
    /// child: its reach past the box when absolute, its flow otherwise.
    fn child(
        &mut self,
        ended: Collector,
        at: At<'a>,
        (used, child_used): (&'a Used, &'a Used),
        own: &Own,
        content: &mut Content,
    ) -> Result<(), Refused> {
        let style = &*used.layout;
        if let Some(text) = self.text(ended, used)? {
            content.add(own, &text);
        }
        if child_used.layout.position == Position::Absolute {
            let reach = self.absolute(at, child_used, style, own)?;
            content.reach.join(reach);
        } else {
            let flow = self.flow(at, child_used, style, own)?;
            content.add(own, &flow);
        }
        Ok(())
    }

    /// Adds the last text run of a box styled `used`.
    fn ended(
        &mut self,
        run: Collector,
        used: &'a Used,
        own: &Own,
        content: &mut Content,
    ) -> Result<(), Refused> {
        if let Some(text) = self.text(run, used)? {
            content.add(own, &text);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "row_bound_asked.rs"]
mod asked;
#[cfg(test)]
#[path = "row_bound_tests.rs"]
mod tests;
