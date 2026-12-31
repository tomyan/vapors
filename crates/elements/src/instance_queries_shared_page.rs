//! The page the shared-text query tests compare
//! (`instance_queries_shared_tests.rs`, `instance_queries_written_tests.rs`):
//! rows of one template whose member carries every kind of attribute a
//! template element has (scope, literal and toggled classes, a literal
//! style, `style:` bindings, plain attributes), with selection on or off.

use vapors_dom::instance::{
    Create, Record, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{BoundProperty, BoundValue, CompiledSheet, Dom, NodeId, Rgba, StyleKey};
use vapors_text::FontSystem;

use crate::document::Document;

pub(super) const FIX: &str = "a compact row's member must answer every attribute as the ordinary mount does, from \
    key texts shared through the document (KeyedTexts::compact_shared); see crates/elements/src/instance_queries.rs \
    and keyed_texts.rs; reproduce: cargo nextest run -p vapors-elements queries_tests::shared";
const SCOPE: &str = "vapors-elements/tests/instance_queries_shared.wisp";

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

/// The root is a node in both mounts, so it may carry attributes; a
/// member's key may not, or the row mounts ordinary
/// (`instance_mount_compact.rs` `member_clause`).
static ROW: StyleKey = StyleKey {
    toggles: &["off"],
    attributes: &[("role", "row"), ("aria-label", "A row")],
    ..key(
        "crates/elements/tests/instance_queries_shared.wisp:1",
        &["row"],
    )
};
/// Toggled classes and bindings: its `class` and `style` are composed
/// for each row, its scope is the key's text.
pub(super) static CELL: StyleKey = StyleKey {
    toggles: &["hot", "dim"],
    style: Some("height: 10px"),
    bound: &[BoundProperty::Width, BoundProperty::BackgroundColor],
    ..key(
        "crates/elements/tests/instance_queries_shared.wisp:2",
        &["cell", "tall"],
    )
};
/// Neither: its scope, `class` and `style` are all the key's texts.
pub(super) static PLAIN: StyleKey = StyleKey {
    style: Some("height: 4px"),
    ..key(
        "crates/elements/tests/instance_queries_shared.wisp:3",
        &["plain"],
    )
};

const fn element(
    key: &'static StyleKey,
    bound: &'static [(BoundProperty, u16)],
    toggles: &'static [(&'static str, u16)],
) -> TemplateKind {
    TemplateKind::Element(TemplateElement {
        key,
        create: Create::Keyed,
        hover_fill: false,
        region_root: false,
        bound,
        toggles,
    })
}

/// `<div class="row" class:off><div class="cell tall" class:hot class:dim
/// style:width style:background-color role aria-label style></div><div
/// class="plain" title></div></div>`
static TEMPLATE: Template = Template {
    site: "crates/elements/tests/instance_queries_shared.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW, &[], &[("off", 0)]),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(
                &CELL,
                &[
                    (BoundProperty::Width, 0),
                    (BoundProperty::BackgroundColor, 1),
                ],
                &[("hot", 1), ("dim", 2)],
            ),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&PLAIN, &[], &[]),
        },
    ],
};

/// The elements a row has: its root, its cell and its plain member.
pub(super) const ELEMENTS: usize = 3;
/// The template's distinct keys.
pub(super) const KEYS: usize = 3;

const CSS: &str = ".row { position: relative; height: 20px; } \
    .cell { position: absolute; top: 0; left: 0; }";

/// One row's values: its cell's bound width, and whether `hot` and
/// `dim` are on. The colour follows the width, so rows differ in both
/// bindings.
#[derive(Clone, Copy)]
pub(super) struct Values {
    pub(super) width: f32,
    pub(super) hot: bool,
    pub(super) dim: bool,
}

/// Four rows covering each toggle combination, each with its own width.
pub(super) const ROWS: [Values; 4] = [
    Values {
        width: 10.0,
        hot: false,
        dim: false,
    },
    Values {
        width: 11.0,
        hot: true,
        dim: false,
    },
    Values {
        width: 12.0,
        hot: false,
        dim: true,
    },
    Values {
        width: 13.0,
        hot: true,
        dim: true,
    },
];

fn record(values: Values) -> Record {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a test width of 10 to 13"
    )]
    let shade = values.width as u8;
    RecordBuilder::new(0, 2)
        .bound(BoundValue::Length(values.width))
        .bound(BoundValue::Color(Rgba::rgb(shade, 2, 3)))
        .toggle(false)
        .toggle(values.hot)
        .toggle(values.dim)
        .finish()
}

/// An empty page under the rules, with selection on or off.
pub(super) fn empty(selected: bool) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.select_compact(selected);
    doc.add_style(CompiledSheet::for_tests(SCOPE, CSS));
    doc
}

/// A row of `values` mounted and appended to the body; its root.
pub(super) fn mount(doc: &mut Document, values: Values) -> NodeId {
    let root = doc.mount_instance(&TEMPLATE, record(values));
    let body = doc.body();
    doc.append(body, root);
    root
}

/// A page of [`ROWS`], not yet updated; its rows' roots. Each row is
/// checked compact with selection on and ordinary with it off, so no
/// test asks nodes where it means to ask a compact row.
pub(super) fn page(selected: bool) -> (Document, Vec<NodeId>) {
    let mut doc = empty(selected);
    let roots: Vec<NodeId> = ROWS.iter().map(|&values| mount(&mut doc, values)).collect();
    for &root in &roots {
        assert_eq!(
            doc.is_node_free(root),
            selected,
            "a row mounted compact with selection off, or ordinary with it on\n{FIX}"
        );
    }
    (doc, roots)
}

/// The compact page and the ordinary page.
pub(super) fn pages() -> ((Document, Vec<NodeId>), (Document, Vec<NodeId>)) {
    (page(true), page(false))
}
