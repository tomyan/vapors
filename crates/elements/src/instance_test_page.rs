//! The pages the node-free instance style tests compare: one template
//! mounted node-free and node by node under the same rules.

use vapors_dom::instance::{
    Create, Record, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{CompiledSheet, Dom, NodeId, StyleKey};
use vapors_text::FontSystem;

use crate::document::Document;
#[cfg(feature = "e712-node-free")]
use crate::error::ElementError;
use crate::update::Viewport;

pub(super) const SCOPE: &str = "vapors-elements/tests/instance_style.wisp";
pub(super) const FIX: &str = "see crates/elements/src/instance_restyle.rs (the refusals of state and :has() rules) and restyle_pass.rs (the root marked when a member's style changes); reproduce: cargo nextest run -p vapors-elements instance::, with --features e712-node-free for the proof-mode tests";

pub(super) static ROW: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_style.wisp:1",
    scope: Some(SCOPE),
    tag: "div",
    classes: &["row"],
    toggles: &["sel"],
    attributes: &[],
    style: None,
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};

pub(super) static CELL: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_style.wisp:2",
    scope: Some(SCOPE),
    tag: "div",
    classes: &["cell"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};

pub(super) const fn element(
    key: &'static StyleKey,
    toggles: &'static [(&'static str, u16)],
) -> TemplateKind {
    TemplateKind::Element(TemplateElement {
        key,
        create: Create::Keyed,
        hover_fill: false,
        region_root: false,
        bound: &[],
        toggles,
    })
}

/// `<div class="row" class:sel={sel}><div class="cell"></div></div>`
pub(super) static TEMPLATE: Template = Template {
    site: "crates/elements/tests/instance_style.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW, &[("sel", 0)]),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&CELL, &[]),
        },
    ],
};

pub(super) const BASE: &str = ".row { position: relative; height: 20px; } \
    .cell { position: absolute; top: 0; left: 0; width: 10px; height: 10px; background-color: rgb(1 2 3); }";

pub(super) fn viewport() -> Viewport {
    Viewport {
        width: 200.0,
        height: 100.0,
        scale: 1.0,
    }
}

/// A record of `toggles`, in slot order.
pub(super) fn record(toggles: &[bool]) -> Record {
    let builder = RecordBuilder::new(0, 0);
    toggles.iter().fold(builder, |b, on| b.toggle(*on)).finish()
}

/// A document of `rows` rows under `css` (after the base rules), node
/// free or node by node, not yet updated; its rows' roots.
pub(super) fn page(css: &str, node_free: bool, rows: usize) -> (Document, Vec<NodeId>) {
    page_of(&TEMPLATE, css, node_free, rows)
}

/// [`page`] of `template`'s rows.
pub(super) fn page_of(
    template: &'static Template,
    css: &str,
    node_free: bool,
    rows: usize,
) -> (Document, Vec<NodeId>) {
    page_with(template, &record(&[false]), css, node_free, rows)
}

/// [`page_of`] with each row's record `record`.
pub(super) fn page_with(
    template: &'static Template,
    record: &Record,
    css: &str,
    node_free: bool,
    rows: usize,
) -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.compact_for_tests(node_free);
    let text: &'static str = Box::leak(format!("{BASE} {css}").into_boxed_str());
    doc.add_style(CompiledSheet::for_tests(SCOPE, text));
    let body = doc.body();
    let roots = (0..rows)
        .map(|_| {
            let root = doc.mount_instance(template, record.clone());
            doc.append(body, root);
            root
        })
        .collect();
    (doc, roots)
}

/// The refusal an update of `css`'s node-free page gives (proof mode).
#[cfg(feature = "e712-node-free")]
pub(super) fn refusal(css: &str) -> String {
    refusal_of(&TEMPLATE, css)
}

/// [`refusal`] for `template`'s rows.
#[cfg(feature = "e712-node-free")]
pub(super) fn refusal_of(template: &'static Template, css: &str) -> String {
    refusal_with(template, &record(&[false]), css)
}

/// [`refusal_of`] with each row's record `record`.
#[cfg(feature = "e712-node-free")]
pub(super) fn refusal_with(template: &'static Template, record: &Record, css: &str) -> String {
    let (mut doc, _) = page_with(template, record, css, true, 2);
    let Err(errors) = doc.update(viewport()) else {
        panic!("{css:?}: the node-free page updated\n{FIX}");
    };
    let refused = errors.iter().find_map(|error| match error {
        ElementError::Refused(why) => Some(why.clone()),
        _ => None,
    });
    refused.unwrap_or_else(|| panic!("{css:?}: no refusal in {errors:?}\n{FIX}"))
}

/// The cell's border box in each row.
pub(super) fn cell_boxes(doc: &Document, roots: &[NodeId]) -> Vec<Option<crate::layout::BoxRect>> {
    let painted = doc.painted().expect("updated");
    roots
        .iter()
        .map(|&root| painted.border_box(doc.children(root)[0]))
        .collect()
}

/// Both pages of `css` after a theme class on the body, which leaves
/// each root's own style as it was and changes its member's.
pub(super) fn themed(css: &str) -> ((Document, Vec<NodeId>), (Document, Vec<NodeId>)) {
    let (mut ours, our_roots) = page(css, true, 2);
    let (mut theirs, their_roots) = page(css, false, 2);
    for doc in [&mut ours, &mut theirs] {
        doc.update(viewport()).expect("updates");
        let body = doc.body();
        doc.set_attribute(body, "class", "theme");
        doc.update(viewport()).expect("updates");
    }
    assert_eq!(
        ours.compact_root_ids().len(),
        2,
        "nothing named a member: the rows stay node-free\n{FIX}"
    );
    ((ours, our_roots), (theirs, their_roots))
}

/// The painted scene, as `Debug` shows it.
pub(super) fn scene(doc: &Document) -> String {
    format!("{:?}", doc.painted().expect("updated").scene().to_scene())
}
