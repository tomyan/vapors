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
use super::instance_judge::{Judged, ShapeKind, Slot};
use super::instance_subtrees::whole;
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
    let reactive = |name: &str| info.unwrappable.iter().any(|signal| signal == name);
    let judged = whole(&component.template, &reactive)?;
    if !recorded_match(&judged, recorded) {
        return None;
    }
    Some(InstanceCode {
        statics: template_static(("WISP_TEMPLATE", component.site_name()), &judged, recorded),
        branch: branch(&judged, returned),
    })
}

/// Whether `recorded` holds one element for each of `judged`'s, as the
/// template static pairs them.
pub(crate) fn recorded_match(judged: &Judged, recorded: &[Recorded]) -> bool {
    let elements = judged
        .nodes
        .iter()
        .filter(|node| node.kind == ShapeKind::Element);
    elements.count() == recorded.len()
}

/// `static {name}: Template = ..;`, its site `site`.
pub(crate) fn template_static(
    (name, site): (&str, &str),
    judged: &Judged,
    recorded: &[Recorded],
) -> String {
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
         static {name}: {INSTANCE}::Template = {INSTANCE}::Template {{ site: {site:?}, nodes: &[\n{nodes}] }};\n"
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
    let (takes, mount) = hand_over(judged, "WISP_TEMPLATE");
    format!(
        "if {takes} {{\n\
         let root = {mount};\n\
         dom.borrow_mut().insert_before(parent, root, before);\n\
         roots.push(Root::Node(root));\n\
         return {returned};\n\
         }}\n"
    )
}

/// The call every compact hand-over makes, a whole component's or a
/// subtree's, by which `allowances.rs` finds one in a mount.
pub(super) const MOUNTS: &str = "__mount_instance(";

/// What asks for and makes an instance of the template static `name`:
/// the condition that the dom takes instances and every hole's type is
/// sealed, whose borrow of the dom ends with it, and the expression that
/// fills the record in slot order and mounts the instance, giving its
/// root.
pub(crate) fn hand_over(judged: &Judged, name: &str) -> (String, String) {
    let (holes, bound, record, probes) = record_code(judged);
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
    let mount = format!(
        "vapors_signals::batch(|| {{\n\
         let record = {INSTANCE}::RecordBuilder::new({holes}, {bound}){record}.finish();\n\
         dom.borrow_mut().{MOUNTS}&{name}, record)\n\
         }})"
    );
    (format!("dom.borrow().__instances(){sealed}"), mount)
}

/// The holes and bound values counted, the record builder's calls in
/// slot order, and each hole's sealed probe.
fn record_code(judged: &Judged) -> (usize, usize, String, Vec<String>) {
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
    (holes, bound, record, probes)
}

#[cfg(test)]
#[path = "instance_emit_tests.rs"]
mod tests;
