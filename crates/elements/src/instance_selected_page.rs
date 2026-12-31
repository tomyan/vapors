//! The page the selection tests compare (`instance_selected_tests.rs`,
//! `instance_refused_tests.rs`): template rows mounted with selection on
//! or off under the same rules.

use vapors_dom::instance::{
    Create, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{CompiledSheet, Dom, NodeId, StyleKey};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

pub(super) const FIX: &str = "see crates/elements/src/instance_select.rs (the switch and counters) and restyle_refused.rs \
    (record during restyle, materialise after); reproduce: cargo nextest run -p vapors-elements \
    instance::selected_tests";
const SCOPE: &str = "vapors-elements/tests/instance_selected.wisp";
pub(super) const ROWS: usize = 3;

/// The row's key lists one toggle, `off`, so a root class can change
/// at a later update (`instance_invalidate_tests.rs`).
static ROW: StyleKey = StyleKey {
    toggles: &["off"],
    ..key("crates/elements/tests/instance_selected.wisp:1", &["row"])
};
static CELL: StyleKey = key("crates/elements/tests/instance_selected.wisp:2", &["cell"]);

const fn key(site: &'static str, classes: &'static [&'static str]) -> StyleKey {
    StyleKey {
        site,
        scope: Some(SCOPE),
        tag: "div",
        classes,
        toggles: &[],
        attributes: &[],
        style: None,
        bound: &[],
        winners: vapors_dom::Winners::Unanalysed,
    }
}

const fn element(key: &'static StyleKey) -> TemplateKind {
    TemplateKind::Element(TemplateElement {
        key,
        create: Create::Keyed,
        hover_fill: false,
        region_root: false,
        bound: &[],
        toggles: &[],
    })
}

/// `<div class="row"><div class="cell"></div></div>`
static TEMPLATE: Template = Template {
    site: "crates/elements/tests/instance_selected.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&CELL),
        },
    ],
};

const BASE: &str = ".row { position: relative; height: 20px; } \
    .cell { position: absolute; top: 0; left: 0; width: 10px; height: 10px; background-color: rgb(1 2 3); }";

pub(super) fn viewport() -> Viewport {
    Viewport {
        width: 200.0,
        height: 100.0,
        scale: 1.0,
    }
}

/// A page of [`ROWS`] rows under `css` after the base rules, with
/// selection on or off, not yet updated; its rows' roots.
pub(super) fn page(css: &str, selected: bool) -> (Document, Vec<NodeId>) {
    let mut doc = empty_page(css, selected);
    let roots = (0..ROWS).map(|_| mount_row(&mut doc)).collect();
    (doc, roots)
}

/// [`page`] with no row mounted.
pub(super) fn empty_page(css: &str, selected: bool) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.select_compact(selected);
    let text: &'static str = Box::leak(format!("{BASE} {css}").into_boxed_str());
    doc.add_style(CompiledSheet::for_tests(SCOPE, text));
    doc
}

/// `<div class="row"></div>`: a template of its root alone, which
/// mounts compact with no reserved id.
static ROOT_ONLY: Template = Template {
    site: "crates/elements/tests/instance_selected_root_only.wisp",
    nodes: &[TemplateNode {
        parent: None,
        kind: element(&ROW),
    }],
};

/// A row of [`ROOT_ONLY`] mounted and not inserted; its root.
pub(super) fn mount_root_only(doc: &mut Document) -> NodeId {
    doc.mount_instance(&ROOT_ONLY, RecordBuilder::new(0, 0).finish())
}

/// A row mounted and not inserted; its root.
pub(super) fn mount_detached(doc: &mut Document) -> NodeId {
    doc.mount_instance(&TEMPLATE, RecordBuilder::new(0, 0).finish())
}

/// A row mounted and appended to the body; its root.
pub(super) fn mount_row(doc: &mut Document) -> NodeId {
    let root = mount_detached(doc);
    let body = doc.body();
    doc.append(body, root);
    root
}

/// [`page`] with `global` as a global sheet, which reaches the body (a
/// scoped one does not), and a line of text in the body after the rows,
/// so a change to the body's text colour shows in the scene.
pub(super) fn page_with(css: &str, global: &str, selected: bool) -> (Document, Vec<NodeId>) {
    let (mut doc, roots) = page(css, selected);
    if !global.is_empty() {
        let rules: &'static str = Box::leak(global.to_owned().into_boxed_str());
        doc.add_global_style(CompiledSheet::for_tests("instance_selected_global", rules));
    }
    let body = doc.body();
    let text = doc.create_text("x");
    doc.append(body, text);
    (doc, roots)
}

/// Adds `css` as a global sheet of its own, after the page's sheets.
pub(super) fn add_rules(doc: &mut Document, css: &str) {
    let rules: &'static str = Box::leak(css.to_owned().into_boxed_str());
    doc.add_global_style(CompiledSheet::for_tests("instance_selected_added", rules));
}

/// [`unselected_scene`] for [`page_with`]'s page.
pub(super) fn unselected_scene_with(css: &str, global: &str) -> String {
    let (mut doc, _) = page_with(css, global, false);
    doc.update(viewport()).expect("the unselected page updates");
    scene(&doc)
}

/// The reserved ids of the compact row at `root`, in template order.
pub(super) fn reserved_ids(doc: &Document, root: NodeId) -> Vec<NodeId> {
    doc.arena.get(root, "selected test").reserved_ids().to_vec()
}

/// The painted scene, as `Debug` shows it.
pub(super) fn scene(doc: &Document) -> String {
    format!("{:?}", doc.painted().expect("updated").scene().to_scene())
}

/// The scene of `css`'s page with selection off, after one update.
pub(super) fn unselected_scene(css: &str) -> String {
    let (mut doc, _) = page(css, false);
    doc.update(viewport()).expect("the unselected page updates");
    scene(&doc)
}
