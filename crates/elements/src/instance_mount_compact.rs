//! The compact mount: whether a template's row may mount
//! compact (E1, its tags; E9, right-to-left text in a literal or a hole)
//! and the row it mounts, its members' refusals kept on its values.

use std::rc::Rc;

use vapors_dom::NodeId;
use vapors_dom::instance::{Record, Template, TemplateKind};

use super::select::COMPACT_TAGS;
use super::{Instance, NodeFree, Values};
use crate::document::Document;

impl Document {
    /// Whether a row of `template` holding `record` mounts compact: the
    /// proof mode mounts every row compact; selection, a row whose
    /// template's tags are plain and whose texts are left to right. Counts
    /// every instance, and each one selection or the proof mode would
    /// judge but sends ordinary: a row refused by its template or its
    /// texts, or any row while an accessibility mirror is attached.
    pub(crate) fn mounts_compact_for(
        &mut self,
        template: &'static Template,
        record: &Record,
    ) -> bool {
        self.instances.compact.counts.instances += 1;
        if !self.mounts_compact() {
            let judged = self.instances.node_free || self.instances.compact.select;
            self.instances.compact.counts.refused_mount += usize::from(judged);
            return false;
        }
        if self.proof_mode() {
            return true;
        }
        let admits = self.template_admits(template) && !holes_right_to_left(template, record);
        self.instances.compact.counts.refused_mount += usize::from(!admits);
        admits
    }

    /// E1 and E9's literals for `template`, judged once and cached by its
    /// address.
    fn template_admits(&mut self, template: &'static Template) -> bool {
        let address = std::ptr::from_ref(template) as usize;
        let cache = &mut self.instances.compact.templates;
        *cache.entry(address).or_insert_with(|| judged(template))
    }

    /// The compact row of `template` holding `record`: its root alone a
    /// node, the rest reserved ids, each member's refusals kept for the
    /// tree check (`check.rs` `check_node`).
    // Kept out of line: its one call site is the mount entry every row
    // takes, ordinary or compact, and the compact mount stays out of it.
    #[inline(never)]
    pub(crate) fn mount_compact(&mut self, template: &'static Template, record: Record) -> NodeId {
        // a node-free root stands as a region, its members the template's
        // boxes (layout/boxes_instance.rs)
        let root = self.template_element(template.root(), &record, false, None);
        (self.arena.get_mut(root, "mount_instance").element_mut())
            .expect("a template's root is an element")
            .region_hint = true;
        self.instances.compact.mounted_any = true;
        self.instances.compact.counts.mounted += 1;
        let reserved = self.reserve_descendants(root, template);
        let member_refused = self.member_refusals(root, template);
        #[allow(unused_mut)] // the proof mode's refusal is set only with the feature
        let mut instance = compact_instance(template, record, reserved, member_refused);
        #[cfg(feature = "e712-node-free")]
        if let Some(free) = instance.node_free_mut().filter(|_| self.proof_mode()) {
            free.mount_refused = mount_clause(template, &free.record);
        }
        self.attach(root, instance);
        root
    }

    /// The proof mode's refusal of `root` at mount, if any, naming the
    /// root and the clause: the proof mode mounts every row compact and
    /// has no ordinary fallback, so the update fails instead.
    #[cfg(feature = "e712-node-free")]
    pub(crate) fn proof_mount_refusal(
        &self,
        root: NodeId,
    ) -> Result<(), crate::error::ElementError> {
        let element = self.arena.get(root, "proof_mount_refusal").element();
        let free = element
            .and_then(|e| e.instance.as_deref())
            .and_then(Instance::node_free);
        let Some(clause) = free.and_then(|free| free.mount_refused.as_deref()) else {
            return Ok(());
        };
        Err(crate::error::ElementError::Refused(format!(
            "the node-free instance at {root:?} is refused at mount: {clause}; the proof mode mounts \
             every row compact and lays none out node by node; fix: drop what the compact mount \
             refuses, or turn the proof mode off (set_node_free_proof)"
        )))
    }

    /// Each template element's refusals below the root, in template
    /// order, under the texts the ordinary mount gives them (`node.rs`
    /// `keyed`, `instance_materialise.rs` `create_keyed`): its key's
    /// shape refusal, then the sheets' keyed refusal (which also notes
    /// the key as analysed). A root with any is marked for the tree check,
    /// as `Document::refuse` marks a node.
    fn member_refusals(&mut self, root: NodeId, template: &Template) -> Box<[String]> {
        let mut refused = Vec::new();
        for node in template.nodes.iter().skip(1) {
            let TemplateKind::Element(made) = &node.kind else {
                continue;
            };
            refused.extend(
                made.key
                    .shape_refusal()
                    .map(|r| format!("create_keyed_element: {r}")),
            );
            let keyed = self.sheets.keyed_refusal(made.key);
            refused.extend(keyed.map(|r| format!("create_keyed_element: {r}")));
        }
        // marked as `Document::refuse` marks a node, so the kept checks and
        // the walk agree; no test can show it red, because the root is
        // checked when its subtree is inserted and the list does not change
        // after mount
        if !refused.is_empty() {
            self.checks.marked.insert(root);
        }
        refused.into()
    }
}

/// A compact row's instance: its record shared, no styles yet, its
/// reserved ids and its members' refusals, not yet admitted by a verdict.
fn compact_instance(
    template: &'static Template,
    record: Record,
    reserved: Box<[NodeId]>,
    member_refused: Box<[String]>,
) -> Instance {
    let values = NodeFree {
        record: Rc::new(record),
        styles: Rc::default(),
        reserved: reserved.into(),
        admitted: false,
        member_refused,
        #[cfg(feature = "e712-node-free")]
        mount_refused: None,
    };
    Instance {
        template,
        values: Values::NodeFree(values),
        views: std::cell::OnceCell::new(),
    }
}

/// Whether every element of `template` has a plain tag (E1), no
/// literal holds right-to-left text (E9), no member's key carries an
/// attribute, and its nodes are listed in document order. Focus and Tab
/// order read a member's `tabindex`, and the accessibility walks read
/// its `role`, through paths that need a node; the compiler's judge
/// refuses every literal attribute, so only a hand-built template meets
/// this. A compact row reports its members' refusals in template order
/// (`check.rs`), which equals the ordinary walk's only for a template
/// listed in document order, as the compiler lists one.
fn judged(template: &Template) -> bool {
    template_clause(template).is_none()
}

/// The first clause of [`judged`] `template` fails, in the order it
/// judges them; `None` when it passes.
fn template_clause(template: &Template) -> Option<String> {
    let literal = |node: &vapors_dom::instance::TemplateNode| matches!(&node.kind, TemplateKind::Literal(text) if right_to_left(text));
    member_clause(template)
        .or_else(|| {
            let found = template.nodes.iter().any(literal);
            found.then(|| "a literal holds right-to-left text (E9)".to_owned())
        })
        .or_else(|| {
            let listed = in_preorder(template);
            (!listed).then(|| "its nodes are not listed in document order".to_owned())
        })
}

/// The first clause a row of `template` holding `record` fails at mount,
/// in production's order (`mounts_compact_for`): the template's, then a
/// record hole's right-to-left text (E9).
#[cfg(feature = "e712-node-free")]
fn mount_clause(template: &Template, record: &Record) -> Option<String> {
    template_clause(template).or_else(|| {
        let found = holes_right_to_left(template, record);
        found.then(|| "a record hole holds right-to-left text (E9)".to_owned())
    })
}

/// The first of `template`'s elements whose tag is not plain (E1), or
/// after the root whose key carries an attribute, as the clause it
/// fails; `None` when every element passes.
fn member_clause(template: &Template) -> Option<String> {
    template.nodes.iter().enumerate().find_map(|(index, node)| {
        let TemplateKind::Element(made) = &node.kind else {
            return None;
        };
        let key = made.key;
        if !COMPACT_TAGS.contains(&key.tag) {
            return Some(format!(
                "its element <{}> has a tag a compact row does not hold (E1)",
                key.tag
            ));
        }
        let (name, _) = key.attributes.first().filter(|_| index > 0)?;
        Some(format!(
            "its member <{}> carries the attribute {name}",
            key.tag
        ))
    })
}

/// Whether each node after the root has its parent among the previous
/// node and that node's ancestors: the template lists a node's whole
/// subtree before its next sibling.
fn in_preorder(template: &Template) -> bool {
    let mut ancestors: Vec<u16> = vec![0];
    for (index, node) in template.nodes.iter().enumerate().skip(1) {
        let Some(parent) = node.parent else {
            return false;
        };
        while ancestors.last().is_some_and(|&last| last != parent) {
            ancestors.pop();
        }
        if ancestors.is_empty() {
            return false;
        }
        ancestors.push(u16::try_from(index).expect("a template of fewer than 2^16 nodes"));
    }
    true
}

/// Whether a hole of `template` shows right-to-left text from `record`
/// (E9); the record does not change after mount.
fn holes_right_to_left(template: &Template, record: &Record) -> bool {
    template.nodes.iter().any(|node| match node.kind {
        TemplateKind::Hole(slot) => right_to_left(record.text(slot)),
        _ => false,
    })
}

fn right_to_left(text: &str) -> bool {
    text.chars().any(crate::bidi::right_to_left)
}
