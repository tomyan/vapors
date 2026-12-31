//! The pages the compact member query tests compare (`instance_queries_reserved_tests.rs`,
//! `instance_queries_scene_tests.rs`): the selected page's first row
//! with selection on, its cell a compact member, and the same page with
//! selection off, its cell a node.

use vapors_dom::NodeId;

use super::super::selected_page::{page, viewport};
use crate::document::Document;

pub(super) const FIX: &str = "a query on a compact row's member must answer as the ordinary mount does, or make \
    the row ordinary first, never panic; see crates/elements/src/instance_queries.rs; reproduce: cargo \
    nextest run -p vapors-elements instance::queries_";

/// A page updated, and its first row's cell.
pub(super) struct Side {
    pub(super) doc: Document,
    pub(super) root: NodeId,
    pub(super) cell: NodeId,
}

/// The compact side and the ordinary side, each updated once.
pub(super) fn sides() -> (Side, Side) {
    let compact = side(true);
    assert!(
        compact.doc.is_node_free(compact.root),
        "the selected page's row did not mount compact, so this test would ask a node\n{FIX}"
    );
    let ordinary = side(false);
    assert!(
        !ordinary.doc.is_node_free(ordinary.root),
        "the control's row mounted compact\n{FIX}"
    );
    (compact, ordinary)
}

fn side(selected: bool) -> Side {
    let (mut doc, roots) = page("", selected);
    doc.update(viewport()).expect("the page lays out");
    let root = roots[0];
    let cell = doc.children(root)[0];
    Side { doc, root, cell }
}

/// The refusals `doc`'s next update reports, node ids blanked, as the two
/// documents number their nodes apart; empty when it lays out.
pub(super) fn refusals(doc: &mut Document) -> String {
    match doc.update(viewport()) {
        Ok(_) => String::new(),
        Err(errors) => blank_ids(&format!("{errors:?}")),
    }
}

/// `text` with every `NodeId(<n>)` written `NodeId(_)`.
fn blank_ids(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("NodeId(") {
        let (head, tail) = rest.split_at(at + "NodeId(".len());
        out.push_str(head);
        out.push('_');
        rest = tail.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    out.push_str(rest);
    out
}
