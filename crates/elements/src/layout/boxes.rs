//! The box tree: what Taffy lays out, derived from the document on each
//! update. An element with `display: none` has no box. Each run of a
//! block's consecutive inline content (text nodes and `display: inline`
//! elements) becomes one anonymous box holding an [`InlineRun`](super::inline::InlineRun); a run
//! that collapses to nothing has no box (the empty anchors `{if}` and
//! `{for}` leave, and the whitespace between blocks).

use rustc_hash::FxHashMap;
use taffy::Display;
use vapors_dom::NodeId;

use super::build_scratch::BuildScratch;
use super::inline::{Collector, InlineSpan};
pub(crate) use super::layout_box::{Content, LayoutBox};
use super::owners::KeptChildren;
use super::paint_extras::PaintExtras;
use crate::arena::Arena;
use crate::node::Kind;
use crate::style::UsedMap;

/// What building reads: the tree, each element's used style, the
/// images, and the focused number field with its selection.
pub(crate) struct Source<'a> {
    pub(crate) arena: &'a Arena,
    pub(crate) used: &'a UsedMap,
    pub(crate) images: &'a crate::images::Images,
    /// The focused text or number field's marks (E6a, 3-E3c).
    pub(crate) text_marks: Option<(NodeId, crate::text_marks::TextMarks)>,
    /// A hinted subtree the build guard admits is laid out as a region
    /// (E559 P2): on in every layout but the fresh regions-off
    /// reference the tests' checks build.
    pub(crate) regions_on: bool,
    /// Each admitted root's members as the build guard built them, for
    /// the root's first ask (`region_nested_keep.rs`).
    pub(crate) guard_built: crate::layout::region::nested::GuardBuilt,
}

impl Source<'_> {
    fn used_style(&self, node: NodeId) -> &crate::style::Used {
        self.used.get(&node).unwrap_or_else(|| {
            let element = crate::check::describe(self.arena, node);
            panic!(
                "layout reached {element} without a used style after restyle ({node:?}): \
                 check that restyle either keeps its style or refuses the element before layout; \
                 reproduce with cargo test -p vapors-elements a_child_without_a_used_style"
            );
        })
    }
}

#[cfg(test)]
thread_local! {
    /// How many of the lists its builds fill (`BuildScratch`: boxes,
    /// keys and slots) this thread has started a build with no storage
    /// for.
    static LISTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Notes one list that a build starts with no storage for, for the
/// tests of the rebuilds that must make one set of lists for all their
/// rows: a build with new lists notes three.
pub(crate) fn note_list() {
    #[cfg(test)]
    LISTS.with(|lists| lists.set(lists.get() + 1));
}

/// How many lists this thread's builds have started with no storage
/// for.
#[cfg(test)]
pub(crate) fn lists_made() -> usize {
    LISTS.with(std::cell::Cell::get)
}

/// Builds the boxes under `root`; box 0 is the root's.
pub(crate) fn build(source: &Source<'_>, root: NodeId) -> Vec<LayoutBox> {
    let mut scratch = BuildScratch::new();
    build_into(source, root, &mut scratch);
    scratch.boxes
}

/// Builds the boxes under `root` into `scratch`'s list, which is empty;
/// box 0 is the root's.
pub(crate) fn build_into(source: &Source<'_>, root: NodeId, scratch: &mut BuildScratch) {
    scratch.taken_empty();
    add_element(source, root, &mut scratch.boxes, (None, regions_on(source)));
}

/// Builds the boxes under `root` into `scratch` as ordinary boxes, no
/// subtree laid out as a region: a region's members (`region_build.rs`).
pub(crate) fn build_members(source: &Source<'_>, root: NodeId, scratch: &mut BuildScratch) {
    scratch.taken_empty();
    add_element(source, root, &mut scratch.boxes, (None, false));
}

/// Whether this build lays hinted subtrees out as regions.
fn regions_on(source: &Source<'_>) -> bool {
    source.regions_on
}

/// Builds `owner`'s box and its children's into `scratch`'s list, which
/// is empty, with a placeholder for each `kept` child in place of its
/// subtree; each placeholder's index with the kept child's slot.
pub(crate) fn build_shallow(
    source: &Source<'_>,
    owner: NodeId,
    kept: &KeptChildren,
    scratch: &mut BuildScratch,
) -> FxHashMap<usize, usize> {
    scratch.taken_empty();
    let boxes = &mut scratch.boxes;
    add_element(source, owner, boxes, (Some(kept), regions_on(source)));
    let placeholder = |&index: &usize| match boxes[index].content {
        Content::Element(node) => Some((index, *kept.get(&node)?)),
        _ => None,
    };
    let placeholders = boxes
        .first()
        .map(|owner| owner.children.iter().filter_map(placeholder));
    placeholders.into_iter().flatten().collect()
}

#[allow(clippy::too_many_lines, clippy::cognitive_complexity)] // the one box built from every style field layout reads
fn add_element(
    source: &Source<'_>,
    node: NodeId,
    boxes: &mut Vec<LayoutBox>,
    (kept, regions): (Option<&KeptChildren>, bool),
) -> Option<usize> {
    let style = source.used_style(node);
    if style.layout.display == Display::None {
        return None;
    }
    let index = boxes.len();
    let field_text = push_element_box(source, node, boxes);
    let root = regions.then(|| super::region::build::region_root(source, node));
    if let Some(Some(row)) = root {
        boxes[index].region = true;
        // The width-free walk (`tree_width_free.rs`) sees no member of a
        // region, whose root is a leaf. A row in the form holds nothing
        // that reads the root's parent's width (no growth, percentage,
        // wrap or baseline alignment: `region_row_form.rs`), so its
        // root's own style decides. No other form is proven so: its
        // root keeps no width-free answer.
        boxes[index].width_free &= row;
        return Some(index);
    }
    if let Some(instance) = instance::node_free(source, node) {
        instance::add_template(source, (node, instance), index, boxes);
        return Some(index);
    }
    let mut run = Collector::new(style.text, style.visible);
    // a number or text field's text is its run; a blank one keeps its
    // line with a no-break space, which paints nothing (3-E3c, E6a)
    if let Some(text) = field_text {
        run.push_text(if text.is_empty() { "\u{a0}" } else { &text });
    }
    for child in box_children(source.arena, node) {
        match &source.arena.get(child, "build").kind {
            Kind::Text(text) => run.push_text(text),
            // No box, and no break in the run around it (CSS Display 3,
            // 2.5: `display: none` generates nothing); a scene anchor
            // keeps a `SceneUsed`, not a `Used` (`restyle_scene`).
            Kind::Element(_) if crate::check::is_scene_anchor(source.arena, child) => {}
            Kind::Element(_) if source.used_style(child).layout.display == Display::None => {}
            Kind::Element(_) if source.used_style(child).inline => {
                add_inline(source, child, &mut run);
            }
            Kind::Element(_) => {
                let ended = std::mem::replace(&mut run, Collector::new(style.text, style.visible));
                add_run(ended, index, boxes);
                let child_box = match kept {
                    Some(kept) if kept.contains_key(&child) => Some(placeholder(child, boxes)),
                    _ => add_element(source, child, boxes, (None, regions)),
                };
                if let Some(child_box) = child_box {
                    boxes[index].children.push(child_box);
                }
            }
        }
    }
    add_run(run, index, boxes);
    super::field_box::mark_run(boxes, index, node);
    Some(index)
}

/// `node`'s own box, with no children, and the text of a text or
/// number field, which is its run.
pub(super) fn element_box(source: &Source<'_>, node: NodeId) -> (LayoutBox, Option<String>) {
    let mut one = Vec::with_capacity(1);
    let field_text = push_element_box(source, node, &mut one);
    (one.pop().expect("a box pushed"), field_text)
}

/// Pushes `node`'s own box, with no children, onto `boxes` as it is
/// made, and finishes it there, rather than returning it to be moved
/// in: a box is up to 736 bytes (`layout_box.rs`), and a list of rows
/// builds thousands.
/// Returns the text of a text or number field, which is its run.
fn push_element_box(
    source: &Source<'_>,
    node: NodeId,
    boxes: &mut Vec<LayoutBox>,
) -> Option<String> {
    let style = source.used_style(node);
    let range = crate::range::of_element(source.arena, node);
    let checked = source
        .arena
        .get(node, "build")
        .element()
        .and_then(crate::checkbox::checked_of);
    let natural = source
        .images
        .natural(source.arena, node)
        .or_else(|| crate::svg::natural(source.arena, node))
        .or(range.map(|_| crate::range::NATURAL_SIZE))
        .or(checked.map(|_| crate::checkbox::natural_size(style.appearance)));
    boxes.push(LayoutBox::replaced(
        Content::Element(node),
        crate::svg::layout_style(source.arena, node, &style.layout),
        natural,
        checked.is_some(),
    ));
    let own = boxes.last_mut().expect("a box pushed");
    let entry = source.arena.get(node, "fixed text");
    own.baseline_row_site = entry.element().is_some_and(|e| e.baseline_row_site);
    own.fixed_text = entry.element().is_some_and(|e| e.fixed_text_site)
        && entry.first_child == entry.last_child
        && entry.first_child.is_some_and(|child| {
            matches!(
                source.arena.get(child, "fixed text child").kind,
                Kind::Text(_)
            )
        })
        && super::fixed_text::independent(&own.style);
    let mut extras = PaintExtras {
        image: source.images.of(source.arena, node).cloned(),
        icon: crate::svg_paint::icon(source.arena, source.used, node),
        svg_shapes: crate::svg_shapes::of(source.arena, source.used, node),
        surface: crate::surfaces::name(source.arena, node).map(Into::into),
        range,
        checked,
        switch: source
            .arena
            .get(node, "build")
            .element()
            .is_some_and(crate::switch::is_switch),
        ..PaintExtras::default()
    };
    let field_text = super::field_box::fill(source, node, &mut own.style, &mut extras);
    own.width_free = super::width_free::eligible(&own.style);
    own.extras = extras.boxed();
    field_text
}

/// A placeholder for kept `child`'s box; its index.
fn placeholder(child: NodeId, boxes: &mut Vec<LayoutBox>) -> usize {
    boxes.push(LayoutBox::new(
        Content::Element(child),
        super::shared_style::default_style(),
    ));
    boxes.len() - 1
}

/// The children of `node` that may have boxes: none for an `svg`,
/// whose paths are drawn as its content (docs/icons.md, Layout).
///
/// Walked along the sibling links, not collected: the build comes
/// through here for every element it makes a box for.
fn box_children(arena: &Arena, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    let drawn_as_content = crate::svg::is(arena, node, "svg");
    (!drawn_as_content)
        .then(|| arena.each_child(node))
        .into_iter()
        .flatten()
}

/// An inline element's text into `run`, its inline descendants' too.
/// A block inside one is refused when styles are read.
fn add_inline(source: &Source<'_>, node: NodeId, run: &mut Collector) {
    let style = source.used_style(node);
    if style.layout.display == Display::None {
        return;
    }
    let (slot, start) = (run.open(), run.position());
    for child in source.arena.each_child(node) {
        match &source.arena.get(child, "build").kind {
            Kind::Text(text) => run.push_text(text),
            Kind::Element(_) => add_inline(source, child, run),
        }
    }
    let span = InlineSpan {
        node,
        range: start..run.position(),
        style: style.text,
        visible: style.visible,
    };
    run.close(slot, span);
}

fn add_run(run: Collector, parent: usize, boxes: &mut Vec<LayoutBox>) {
    let Some(run) = run.finish() else {
        return;
    };
    let index = boxes.len();
    boxes.push(LayoutBox::new(
        Content::Text(run),
        super::shared_style::run_style(),
    ));
    boxes[parent].children.push(index);
}

#[path = "boxes_instance.rs"]
pub(crate) mod instance;

#[cfg(test)]
#[path = "boxes_children_tests.rs"]
mod children_tests;
