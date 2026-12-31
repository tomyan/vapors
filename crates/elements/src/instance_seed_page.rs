//! The page the seed tests compare (`instance_seed_tests.rs`): rows of a
//! cell holding the record's text, its width bound and its class `on`
//! toggled from the record, and a second cell, mounted with selection on
//! or off under the same rules, written to the same way.

use vapors_dom::instance::{
    Create, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{BoundProperty, BoundValue, CompiledSheet, Dom, NodeId, StyleKey};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

pub(super) const FIX: &str = "a row made ordinary by a mutation takes its members' styles from its instance \
    (instance_seed.rs); reproduce: cargo nextest run -p vapors-elements seed::tests";
const SCOPE: &str = "vapors-elements/tests/instance_seed.wisp";
pub(super) const ROWS: usize = 3;

static ROW: StyleKey = key("crates/elements/tests/instance_seed.wisp:1", &["row"]);
static CELL: StyleKey = key("crates/elements/tests/instance_seed.wisp:2", &["cell"]);
static BOUND_CELL: StyleKey = StyleKey {
    toggles: &["on"],
    bound: &[BoundProperty::Width],
    ..key("crates/elements/tests/instance_seed.wisp:3", &["cell"])
};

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
    TemplateKind::Element(element_of(key))
}

const fn element_of(key: &'static StyleKey) -> TemplateElement {
    TemplateElement {
        key,
        create: Create::Keyed,
        hover_fill: false,
        region_root: false,
        bound: &[],
        toggles: &[],
    }
}

/// `<div class="row"><div class="cell" class:on style:width>{0}</div><div class="cell"></div></div>`
static TEMPLATE: Template = Template {
    site: "crates/elements/tests/instance_seed.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW),
        },
        TemplateNode {
            parent: Some(0),
            kind: TemplateKind::Element(TemplateElement {
                bound: &[(BoundProperty::Width, 0)],
                toggles: &[("on", 0)],
                ..element_of(&BOUND_CELL)
            }),
        },
        TemplateNode {
            parent: Some(1),
            kind: TemplateKind::Hole(0),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&CELL),
        },
    ],
};

const BASE: &str = ".row { display: flex; height: 20px; } \
    .cell { width: 40px; height: 10px; background-color: rgb(1 2 3); }";

pub(super) fn viewport() -> Viewport {
    Viewport {
        width: 200.0,
        height: 100.0,
        scale: 1.0,
    }
}

/// A document under `css` after the base rules, selection on or off,
/// no rows yet.
pub(super) fn document(css: &str, selected: bool) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.select_compact(selected);
    let text: &'static str = Box::leak(format!("{BASE} {css}").into_boxed_str());
    doc.add_style(CompiledSheet::for_tests(SCOPE, text));
    doc
}

/// A row showing `text`, mounted and not inserted; its root.
pub(super) fn mount_detached(doc: &mut Document, text: &str) -> NodeId {
    let record = RecordBuilder::new(1, 1)
        .text(&text)
        .bound(BoundValue::Length(44.0))
        .toggle(true);
    doc.mount_instance(&TEMPLATE, record.finish())
}

/// [`ROWS`] rows appended to the body, not yet updated; their roots.
pub(super) fn page(css: &str, selected: bool) -> (Document, Vec<NodeId>) {
    let mut doc = document(css, selected);
    let body = doc.body();
    let roots = (0..ROWS)
        .map(|row| {
            let root = mount_detached(&mut doc, &format!("row {row}"));
            doc.append(body, root);
            root
        })
        .collect();
    (doc, roots)
}

/// The nodes under `root` in template order (the first cell, its text,
/// the second cell): its reserved ids while compact, its nodes after.
pub(super) fn members(doc: &Document, root: NodeId) -> Vec<NodeId> {
    let reserved = doc.arena.get(root, "seed test").reserved_ids().to_vec();
    if !reserved.is_empty() {
        return reserved;
    }
    let cells = doc.children(root);
    vec![cells[0], doc.children(cells[0])[0], cells[1]]
}

/// The painted scene, as `Debug` shows it, each text's id left out:
/// ids follow the order texts are first shaped in, which a restyle of
/// more elements changes without changing what is painted.
pub(super) fn scene(doc: &Document) -> String {
    let shown = format!("{:?}", doc.painted().expect("updated").scene().to_scene());
    let mut out = String::with_capacity(shown.len());
    let mut rest = shown.as_str();
    while let Some(at) = rest.find("TextId(") {
        out.push_str(&rest[..at]);
        out.push_str("TextId(_)");
        let after = &rest[at + "TextId(".len()..];
        rest = &after[after.find(')').expect("TextId's closing parenthesis") + 1..];
    }
    out.push_str(rest);
    out
}

/// The rows made ordinary with their members' styles taken from their
/// instance, since the document was made.
pub(super) fn seeded(doc: &Document) -> usize {
    doc.instances.compact.seeded
}

/// An update's errors, its scene when it painted, and the elements it
/// restyled.
pub(super) type Outcome = (String, Option<String>, usize);

/// What the selection-on and selection-off pages must agree on after
/// an update: its errors, the scene when it painted, and the elements
/// it restyled.
pub(super) fn outcome(doc: &mut Document) -> Outcome {
    let errors = doc.update(viewport()).map(|_| ()).err().unwrap_or_default();
    let painted = doc.painted().map(|_| scene(doc));
    (
        format!("{errors:?}"),
        painted,
        doc.update_counts().elements_restyled,
    )
}
