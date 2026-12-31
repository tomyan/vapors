//! What a deferred row's layout needs, kept from the update that
//! deferred it: its descendants in tree order, each element's used
//! style and each text. A reader that asks for a descendant's box
//! (`painted_rows.rs`) has the row laid out by itself from this, at the
//! size the page gave the row, and the answer is what building every
//! box would have given (`row_defer_tests.rs`). Nothing written to the
//! tree after the update changes it, so a read before the next update
//! answers as of the last one. A node-free instance, the row or one
//! under it, is held by its shared values (`row_record_members.rs`),
//! its members made only when a reader asks.

use std::borrow::Cow;
use std::rc::Rc;

use rustc_hash::FxHashMap;
use taffy::prelude::length;
use vapors_dom::NodeId;
use vapors_text::FontSystem;

use crate::arena::Arena;
use crate::layout::{Content, LayoutBox, Source, lay_out_alone};
use crate::node::{Element, Kind, Node};
use crate::slot_list::SlotList;
use crate::style::{Used, UsedMap};

#[path = "row_record_members.rs"]
mod members;
use members::Shared;

/// One node under a row; `parent` is its parent's place in the record,
/// `None` under the row itself.
struct Entry {
    node: NodeId,
    parent: Option<usize>,
    kind: EntryKind,
}

enum EntryKind {
    Element(Cow<'static, str>, Rc<Used>),
    Text(Box<str>),
}

/// A box of the row laid out by itself: an element's or an anonymous one.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub(crate) node: Option<NodeId>,
    /// The box it is placed against, `None` for the row's.
    parent: Option<usize>,
    /// Where that box's border box places it.
    location: [f32; 2],
    pub(crate) size: [f32; 2],
    /// Its left and top border widths.
    pub(crate) border: [f32; 2],
    pub(crate) visible: bool,
}

/// A deferred row's descendants and, once asked, where each is.
pub(crate) struct RowRecord {
    row: Rc<Used>,
    entries: Vec<Entry>,
    /// Each node-free instance, with the entry of its root (`None` for
    /// the row itself): its members are no entries.
    instances: Vec<(Option<usize>, Shared)>,
    /// The row's boxes as last laid out, with what they were laid out for.
    places: Option<(LaidFor, Rc<[Place]>)>,
}

/// A row's border box size and the scale, as bits: a layout is another
/// row size's or scale's only when both are the same.
type LaidFor = [u32; 3];

impl RowRecord {
    /// `row`'s record. `None` when an element under it has no used
    /// style: the row is then built.
    pub(crate) fn of(arena: &Arena, used: &UsedMap, row: NodeId) -> Option<Self> {
        let mut entries = Vec::new();
        let mut instances = Vec::new();
        if let Some(instance) = arena.get(row, "row_record").node_free_instance() {
            instances.push((None, Shared::of(row, instance)));
        }
        let mut stack: Vec<(NodeId, Option<usize>)> = Vec::new();
        push_children(arena, row, None, &mut stack);
        while let Some((node, parent)) = stack.pop() {
            let at = entries.len();
            let kind = match &arena.get(node, "row_record").kind {
                Kind::Text(text) => EntryKind::Text(text.as_str().into()),
                Kind::Element(element) => {
                    let style = Rc::clone(used.get(&node)?);
                    if let Some(instance) = element.instance.as_deref().filter(|i| i.is_node_free())
                    {
                        instances.push((Some(at), Shared::of(node, instance)));
                    }
                    if style.layout.display != taffy::Display::None {
                        push_children(arena, node, Some(at), &mut stack);
                    }
                    EntryKind::Element(element.tag.clone(), style)
                }
            };
            entries.push(Entry { node, parent, kind });
        }
        let row = Rc::clone(used.get(&row)?);
        Some(Self {
            row,
            entries,
            instances,
            places: None,
        })
    }

    /// Whether it holds a node-free instance.
    pub(crate) fn has_instances(&self) -> bool {
        !self.instances.is_empty()
    }

    /// Each node-free instance it holds whose root `arena` still holds
    /// with values other than the ones held: the root and what differs.
    pub(crate) fn mismatched<'a>(
        &'a self,
        arena: &'a Arena,
    ) -> impl Iterator<Item = (NodeId, &'static str)> + 'a {
        let held = |shared: &&Shared| arena.contains(shared.root());
        let instances = self.instances.iter().map(|(_, shared)| shared);
        instances
            .filter(held)
            .filter_map(move |shared| Some((shared.root(), shared.mismatch(arena)?)))
    }

    /// The roots of the node-free instances it holds.
    pub(crate) fn instance_roots(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.instances.iter().map(|(_, shared)| shared.root())
    }

    /// What differs for the instance it holds at `root`, as
    /// [`Self::mismatched`] answers it; `None` when the values are all
    /// its own, when it holds no instance there, or when `arena` no
    /// longer holds the root.
    pub(crate) fn mismatch_at(&self, arena: &Arena, root: NodeId) -> Option<&'static str> {
        let (_, shared) = self
            .instances
            .iter()
            .find(|(_, shared)| shared.root() == root)?;
        arena.contains(root).then(|| shared.mismatch(arena))?
    }

    /// The elements under the row, each with its place among the entries.
    pub(crate) fn elements(&self) -> impl Iterator<Item = NodeId> + '_ {
        let element = |entry: &&Entry| matches!(entry.kind, EntryKind::Element(..));
        let nodes = self.entries.iter().filter(element).map(|entry| entry.node);
        nodes.chain(
            self.instances
                .iter()
                .flat_map(|(_, shared)| shared.elements()),
        )
    }

    /// Where the row's boxes are when the row's border box is `size`
    /// at `scale`, laid out now unless the last layout was for both.
    pub(crate) fn places(
        &mut self,
        size: [f32; 2],
        scale: f32,
        fonts: &mut FontSystem,
    ) -> Rc<[Place]> {
        let asked = [size[0].to_bits(), size[1].to_bits(), scale.to_bits()];
        if let Some((_, places)) = self.places.as_ref().filter(|(laid, _)| *laid == asked) {
            return Rc::clone(places);
        }
        let places = self.laid_out(size, scale, fonts);
        self.places = Some((asked, Rc::clone(&places)));
        places
    }

    fn laid_out(&self, size: [f32; 2], scale: f32, fonts: &mut FontSystem) -> Rc<[Place]> {
        let mut arena = Arena::default();
        let mut used = UsedMap::default();
        let root = arena.insert(Node::new(Kind::Element(Element::new("div"))));
        used.insert(root, Rc::new(sized(&self.row, size)));
        let mut made = Vec::with_capacity(self.entries.len());
        let mut names = FxHashMap::default();
        for entry in &self.entries {
            let parent = entry.parent.map_or(root, |at| made[at]);
            let node = match &entry.kind {
                EntryKind::Text(text) => arena.insert(Node::new(Kind::Text(text.to_string()))),
                EntryKind::Element(tag, style) => {
                    let node = arena.insert(Node::new(Kind::Element(Element::new(tag))));
                    used.insert(node, Rc::clone(style));
                    names.insert(node, (entry.node, style.visible));
                    node
                }
            };
            append(&mut arena, parent, node);
            made.push(node);
        }
        for (at, shared) in &self.instances {
            let parent = at.map_or(root, |at| made[at]);
            shared.add((&mut arena, &mut used), &mut names, parent, append);
        }
        let images = crate::images::Images::default();
        let source = Source {
            arena: &arena,
            used: &used,
            images: &images,
            text_marks: None,
            regions_on: false,
            guard_built: crate::layout::region::nested::GuardBuilt::default(),
            rows: None,
        };
        let boxes = lay_out_alone(&source, root, fonts, scale, (size[0], size[1]));
        placed(&boxes, &names).into()
    }
}

/// The row's style with its border box fixed at `size` and no margin:
/// what the page's layout resolved it to.
fn sized(row: &Used, size: [f32; 2]) -> Used {
    let mut style = (*row.layout).clone();
    style.box_sizing = taffy::BoxSizing::BorderBox;
    style.size = taffy::Size {
        width: length(size[0]),
        height: length(size[1]),
    };
    style.min_size = taffy::Size::auto();
    style.max_size = taffy::Size::auto();
    style.margin = taffy::Rect {
        left: length(0.0),
        right: length(0.0),
        top: length(0.0),
        bottom: length(0.0),
    };
    Used {
        layout: Rc::new(style),
        ..row.clone()
    }
}

/// `node`'s children, last first, onto `stack`, so they pop in order.
fn push_children(
    arena: &Arena,
    node: NodeId,
    at: Option<usize>,
    stack: &mut Vec<(NodeId, Option<usize>)>,
) {
    let from = stack.len();
    stack.extend(arena.each_child(node).map(|child| (child, at)));
    stack[from..].reverse();
}

/// Links `node` as `parent`'s last child.
fn append(arena: &mut Arena, parent: NodeId, node: NodeId) {
    let last = arena.get(parent, "row_record").last_child;
    let child = arena.get_mut(node, "row_record");
    (child.parent, child.previous) = (Some(parent), last);
    match last {
        Some(last) => arena.get_mut(last, "row_record").next = Some(node),
        None => arena.get_mut(parent, "row_record").first_child = Some(node),
    }
    arena.get_mut(parent, "row_record").last_child = Some(node);
}

/// Every box under box 0, each after the box it is placed against: the
/// box whose children it is among, or the one that is its containing
/// block (`LayoutBox::hoisted`).
fn placed(boxes: &SlotList<LayoutBox>, names: &FxHashMap<NodeId, (NodeId, bool)>) -> Vec<Place> {
    let mut places = Vec::new();
    let mut seen = rustc_hash::FxHashSet::default();
    let mut stack = vec![(0, None)];
    while let Some((index, at)) = stack.pop() {
        let own = &boxes[index];
        for &child in own.hoisted.iter().chain(&own.children) {
            if !seen.insert(child) {
                continue;
            }
            let layout = &boxes[child].layout;
            let name = match boxes[child].content {
                Content::Element(node) => names.get(&node).copied(),
                _ => None,
            };
            stack.push((child, Some(places.len())));
            places.push(Place {
                node: name.map(|(node, _)| node),
                parent: at,
                location: [layout.location.x, layout.location.y],
                size: [layout.size.width, layout.size.height],
                border: [layout.border.left, layout.border.top],
                visible: name.is_some_and(|(_, visible)| visible),
            });
        }
    }
    places
}

/// The corner of the box at `index` when the row's border box is at
/// `corner`: each location added down from the row, as the page's
/// placement adds them (`layout/region_place.rs` `rect_of`).
pub(crate) fn corner_of(places: &[Place], index: usize, corner: [f32; 2]) -> [f32; 2] {
    let mut chain = vec![index];
    while let Some(parent) = places[*chain.last().expect("never empty")].parent {
        chain.push(parent);
    }
    chain.iter().rev().fold(corner, |[x, y], &at| {
        [x + places[at].location[0], y + places[at].location[1]]
    })
}
