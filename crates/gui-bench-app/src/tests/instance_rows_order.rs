//! The order rows among the dashboard's node-free roots. The sidebar's
//! brand and user cells mount as compact regions of their own beside its
//! nav block, so the node-free tests pick the order rows by their class
//! and count the sidebar's regions apart.
use std::collections::HashSet;
use vapors_dom::NodeId;
use vapors_elements::Document;

/// The order rows' node-free roots, in document order.
pub(super) fn order_row_roots(doc: &Document) -> Vec<NodeId> {
    doc.node_free_root_ids()
        .into_iter()
        .filter(|&root| is_order_row(doc, root))
        .collect()
}

/// How many order rows are node-free.
pub(super) fn order_rows(doc: &Document) -> usize {
    order_row_roots(doc).len()
}

/// The ids reserved by node-free roots that are not order rows: the
/// sidebar's regions, which a search leaves in place.
pub(super) fn other_reserved_slots(doc: &Document) -> usize {
    let others = doc
        .node_free_root_ids()
        .into_iter()
        .filter(|&root| !is_order_row(doc, root));
    others.map(|root| doc.reserved_ids(root).len()).sum()
}

/// More than any node-free root's template nodes.
const NODES: usize = 64;

/// The distinct element inputs of node-free roots that are not order
/// rows: the kept template entries the sidebar's regions hold, which a
/// search leaves in place.
pub(super) fn other_template_inputs(doc: &Document) -> usize {
    let others = doc
        .node_free_root_ids()
        .into_iter()
        .filter(|&root| !is_order_row(doc, root));
    let inputs = others
        .flat_map(|root| (1..NODES).filter_map(move |at| doc.instance_element_inputs(root, at)));
    inputs.collect::<HashSet<String>>().len()
}

fn is_order_row(doc: &Document, root: NodeId) -> bool {
    doc.attribute(root, "class")
        .is_some_and(|class| class.split_whitespace().any(|name| name == "order-row"))
}
