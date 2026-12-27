//! The generated code of an instanceable component (E712): the template
//! static (each node's kind, key, parent and slots, in the order the
//! node-by-node code creates them) and the mount's hand-over branch,
//! which fills the instance's record and hands both to a dom that takes
//! instances, before the node-by-node code, which stays for every other
//! dom. A component is instanceable when the judge admits its markup
//! (`instance_judge.rs`), no value names a signal here, and its crate
//! names `Document`; at run time each hole's type must also be sealed
//! (`vapors_dom::text_hole`), or the mount builds node by node.

use std::fmt::Write as _;

use vapors_dom::{BoundKind, BoundProperty};

use super::allowances::Allowance;
use super::instance_judge::{Judged, ShapeKind, Slot, judge};
use super::script::ScriptInfo;
use crate::ast::Component;
use crate::build::DomPath;

const DOM: &str = "vapors_elements::__wisp::dom";
const INSTANCE: &str = "vapors_elements::__wisp::dom::instance";

/// One element as the node-by-node code creates it (`style_key.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Recorded {
    /// Its key static.
    pub(crate) key: String,
    /// The `Dom` call that creates it.
    pub(crate) create: &'static str,
    pub(crate) hover_fill: bool,
    pub(crate) region_root: bool,
}

/// What an instanceable component adds to its file.
pub(crate) struct InstanceCode {
    /// The template static, beside the key statics.
    pub(crate) statics: String,
    /// The hand-over, first in the mount's template body.
    pub(crate) branch: String,
}

/// The instance code of `component`, or `None` when it builds node by
/// node only. `returned` is what the mount's closure returns.
pub(crate) fn instance_code(
    component: &Component,
    info: &ScriptInfo,
    recorded: &[Recorded],
    (dom, returned): (DomPath, &str),
) -> Option<InstanceCode> {
    if dom != DomPath::Elements {
        return None;
    }
    let judged = judge(&component.template).ok()?;
    let reactive = |name: &str| info.unwrappable.iter().any(|signal| signal == name);
    if judged.slots.iter().any(|slot| reactive(slot_name(slot))) {
        return None;
    }
    let elements = judged
        .nodes
        .iter()
        .filter(|node| node.kind == ShapeKind::Element);
    if elements.count() != recorded.len() {
        return None;
    }
    Some(InstanceCode {
        statics: template_static(component.site_name(), &judged, recorded),
        branch: branch(&judged, returned),
    })
}

fn slot_name(slot: &Slot) -> &str {
    match slot {
        Slot::Text { name, .. } | Slot::Bound { name, .. } | Slot::Toggle { name, .. } => name,
    }
}

/// `static WISP_TEMPLATE: Template = ..;`
fn template_static(site: &str, judged: &Judged, recorded: &[Recorded]) -> String {
    let mut elements = recorded.iter();
    let mut nodes = String::new();
    for (at, node) in judged.nodes.iter().enumerate() {
        let parent = node
            .parent
            .map_or_else(|| "None".to_owned(), |parent| format!("Some({parent}u16)"));
        let kind = match &node.kind {
            ShapeKind::Element => {
                let element = elements.next().expect("counted equal in instance_code");
                format!(
                    "{INSTANCE}::TemplateKind::Element({})",
                    element_static(at, element, judged)
                )
            }
            ShapeKind::Literal(text) => format!("{INSTANCE}::TemplateKind::Literal({text:?})"),
            ShapeKind::Hole(slot) => format!("{INSTANCE}::TemplateKind::Hole({slot}u16)"),
        };
        let _ = writeln!(
            nodes,
            "{INSTANCE}::TemplateNode {{ parent: {parent}, kind: {kind} }},"
        );
    }
    format!(
        "/// The template every instance shares (E712): its nodes in creation order.\n\
         static WISP_TEMPLATE: {INSTANCE}::Template = {INSTANCE}::Template {{ site: {site:?}, nodes: &[\n{nodes}] }};\n"
    )
}

/// A template element: key, create call, hints, and its slots.
fn element_static(at: usize, element: &Recorded, judged: &Judged) -> String {
    let create = match element.create {
        "create_baseline_text_row" => "BaselineRow",
        "create_fixed_text_element" => "FixedText",
        _ => "Keyed",
    };
    let (mut bound, mut toggles) = (String::new(), String::new());
    let (mut bound_slot, mut toggle_slot) = (0u16, 0u16);
    for slot in &judged.slots {
        match slot {
            Slot::Bound { node, property, .. } => {
                if *node == at {
                    let property = bound_property(property);
                    let _ = write!(
                        bound,
                        "({DOM}::BoundProperty::{property:?}, {bound_slot}u16), "
                    );
                }
                bound_slot += 1;
            }
            Slot::Toggle { node, class, .. } => {
                if *node == at {
                    let _ = write!(toggles, "({class:?}, {toggle_slot}u16), ");
                }
                toggle_slot += 1;
            }
            Slot::Text { .. } => {}
        }
    }
    format!(
        "{INSTANCE}::TemplateElement {{ key: &{key}, create: {INSTANCE}::Create::{create}, \
         hover_fill: {hover}, region_root: {region}, bound: &[{bound}], toggles: &[{toggles}] }}",
        key = element.key,
        hover = element.hover_fill,
        region = element.region_root,
    )
}

/// The property a `style:` binding names; the key's own emission has
/// refused any other before this runs (`style_binding.rs`).
fn bound_property(css: &str) -> BoundProperty {
    BoundProperty::from_css(css).unwrap_or_else(|| {
        unreachable!("`style:{css}` was refused by the key's emission before the template")
    })
}

/// The hand-over: when the dom takes instances and every hole's type is
/// sealed, the record is filled in slot order, the root made and placed,
/// and the closure returns before the node-by-node code.
fn branch(judged: &Judged, returned: &str) -> String {
    let mut record = String::new();
    let (mut holes, mut bound) = (0, 0);
    let mut probes = Vec::new();
    for slot in &judged.slots {
        match slot {
            Slot::Text { name, .. } => {
                holes += 1;
                probes.push(format!("{DOM}::text_hole::Hole(&{name}).text_is_sealed()"));
                let _ = write!(record, ".text(&{name})");
            }
            Slot::Bound { property, name, .. } => {
                bound += 1;
                let kind = match bound_property(property).kind() {
                    BoundKind::Color => "Color",
                    BoundKind::Length => "Length",
                };
                let _ = write!(record, ".bound({DOM}::BoundValue::{kind}({name}))");
            }
            Slot::Toggle { name, .. } => {
                let _ = write!(record, ".toggle({name})");
            }
        }
    }
    let sealed = if probes.is_empty() {
        String::new()
    } else {
        format!(
            " && {{ {allow} use {DOM}::text_hole::{{Sealed as _, ViaEffect as _}}; {} }}",
            probes.join(" && "),
            allow = Allowance::SealedProbe.attribute()
        )
    };
    // inside `batch`, as the set-once path's holes are (`text.rs`
    // `emit_batched`): a top-level mount flushes effects a caught panic
    // left scheduled where the node-by-node mount would
    format!(
        "if dom.borrow().__instances(){sealed} {{\n\
         let root = vapors_signals::batch(|| {{\n\
         let record = {INSTANCE}::RecordBuilder::new({holes}, {bound}){record}.finish();\n\
         dom.borrow_mut().__mount_instance(&WISP_TEMPLATE, record)\n\
         }});\n\
         dom.borrow_mut().insert_before(parent, root, before);\n\
         roots.push(Root::Node(root));\n\
         return {returned};\n\
         }}\n"
    )
}

#[cfg(test)]
#[path = "instance_emit_tests.rs"]
mod tests;
