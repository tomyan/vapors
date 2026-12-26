//! A node-free instance's boxes (E712 proof mode): under its root's
//! box, each template element's box and each run of its text, built as
//! `add_element` builds a node's from the instance's template, record
//! and template styles (`instance_restyle.rs`). Each element box names
//! the root, the node that stands for the instance; the region record
//! takes each one's style by template index (`template_member_styles`).

use std::rc::Rc;

use taffy::Display;
use vapors_dom::NodeId;
use vapors_dom::instance::{Create, TemplateKind};

use super::{Collector, Content, LayoutBox, Source, add_run};
use crate::instance::Instance;
use crate::style::Used;

/// The instance `node` is the node-free root of, if it is one.
pub(crate) fn node_free<'a>(source: &Source<'a>, node: NodeId) -> Option<&'a Instance> {
    let element = source.arena.get(node, "build").element()?;
    element
        .instance
        .as_deref()
        .filter(|instance| instance.node_free)
}

/// The template's boxes and runs under the root's box `index`, in the
/// order `add_element` builds a node's.
pub(super) fn add_template(
    source: &Source<'_>,
    (root, instance): (NodeId, &Instance),
    index: usize,
    boxes: &mut Vec<LayoutBox>,
) {
    let used = source.used_style(root);
    add_children(source, (root, instance), (0, index, used), boxes);
}

fn add_children(
    source: &Source<'_>,
    (root, instance): (NodeId, &Instance),
    (parent, index, style): (u16, usize, &Used),
    boxes: &mut Vec<LayoutBox>,
) {
    let mut run = Collector::new(style.text, style.visible);
    for child in children(instance, parent) {
        match &instance.template.nodes[usize::from(child)].kind {
            TemplateKind::Literal(text) => run.push_text(text),
            TemplateKind::Hole(slot) => run.push_text(instance.record.text(*slot)),
            TemplateKind::Element(element) => {
                let used = used_of(instance, child);
                if used.layout.display == Display::None {
                    continue;
                }
                assert!(
                    !used.inline,
                    "a node-free instance's element at {} is inline, which the E712 proof mode does not lay out; \
                     run without the proof mode",
                    element.key.site
                );
                let ended = std::mem::replace(&mut run, Collector::new(style.text, style.visible));
                add_run(ended, index, boxes);
                let fixed = element.create == Create::FixedText && only_text(instance, child);
                let child_box = push_template_box(root, used, fixed, boxes);
                boxes[index].children.push(child_box);
                add_children(source, (root, instance), (child, child_box, used), boxes);
            }
        }
    }
    add_run(run, index, boxes);
}

/// The template indices of `parent`'s children, in order.
fn children(instance: &Instance, parent: u16) -> impl Iterator<Item = u16> + '_ {
    let count = u16::try_from(instance.template.nodes.len()).expect("a template's nodes fit u16");
    (1..count)
        .filter(move |&index| instance.template.nodes[usize::from(index)].parent == Some(parent))
}

/// Whether `element`'s one child is a text node, as a fixed-text site's
/// node must hold (`push_element_box`).
fn only_text(instance: &Instance, element: u16) -> bool {
    let mut under = children(instance, element);
    let first = under.next();
    under.next().is_none()
        && first.is_some_and(|only| {
            !matches!(
                instance.template.nodes[usize::from(only)].kind,
                TemplateKind::Element(_)
            )
        })
}

/// The used style of template element `index`.
pub(crate) fn used_of(instance: &Instance, index: u16) -> &Rc<Used> {
    instance.styles.used(usize::from(index)).unwrap_or_else(|| {
        panic!(
            "a node-free instance's element {index} has no used style at layout: restyle_instance styles \
             every template element after its root (instance_restyle.rs)"
        )
    })
}

/// A plain element's box, as `push_element_box` makes one for a node
/// with no image, field, svg, range or checkbox: the root names it.
fn push_template_box(root: NodeId, used: &Used, fixed: bool, boxes: &mut Vec<LayoutBox>) -> usize {
    let index = boxes.len();
    let style = Rc::clone(&used.layout);
    boxes.push(LayoutBox::replaced(
        Content::Element(root),
        style,
        None,
        false,
    ));
    let own = boxes.last_mut().expect("a box pushed");
    own.fixed_text = fixed && super::super::fixed_text::independent(&own.style);
    own.width_free = super::super::width_free::eligible(&own.style);
    index
}

/// Whether the instance's root holds no in-flow content: every child an
/// element out of flow (absolute, which is also how Taffy takes fixed)
/// or not displayed, or text that collapses to nothing. Its content then
/// adds nothing to its size, so a size ask needs no member laid out.
pub(crate) fn out_of_flow_only(instance: &Instance) -> bool {
    children(instance, 0).all(
        |child| match &instance.template.nodes[usize::from(child)].kind {
            TemplateKind::Literal(text) => text.trim_ascii().is_empty(),
            TemplateKind::Hole(slot) => instance.record.text(*slot).trim_ascii().is_empty(),
            TemplateKind::Element(_) => {
                let layout = &used_of(instance, child).layout;
                layout.display == Display::None || layout.position == taffy::Position::Absolute
            }
        },
    )
}

/// The template element indices of the element boxes `add_template`
/// builds, in build order: element boxes after the root's.
pub(crate) fn element_indices(instance: &Instance) -> Vec<u16> {
    let mut out = Vec::new();
    walk_elements(instance, 0, &mut out);
    out
}

fn walk_elements(instance: &Instance, parent: u16, out: &mut Vec<u16>) {
    for child in children(instance, parent) {
        if !matches!(
            instance.template.nodes[usize::from(child)].kind,
            TemplateKind::Element(_)
        ) {
            continue;
        }
        if used_of(instance, child).layout.display == Display::None {
            continue;
        }
        out.push(child);
        walk_elements(instance, child, out);
    }
}
