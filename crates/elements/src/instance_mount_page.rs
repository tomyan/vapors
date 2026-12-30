//! The templates and pages the mount-selection tests compare
//! (`instance_mount_tests.rs`, `instance_mount_errors_tests.rs`, N1 S2):
//! rows mounted with selection on or off, run through the same steps.

use vapors_dom::instance::{
    Create, Record, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{CompiledSheet, Dom, KeyWinners, NodeId, StyleKey, Winners};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::error::ElementError;
use crate::update::Viewport;

pub(super) const FIX: &str = "see crates/elements/src/instance_select.rs (E1 and E9 at mount) and check.rs (a compact \
    root's members' refusals); reproduce: cargo nextest run -p vapors-elements instance::select::mount";
const SCOPE: &str = "vapors-elements/tests/instance_mount.wisp";
pub(super) const ROWS: usize = 2;
/// Right-to-left text: "shalom".
pub(super) const HEBREW: &str = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";

pub(super) const fn key(tag: &'static str, classes: &'static [&'static str]) -> StyleKey {
    StyleKey {
        site: "crates/elements/tests/instance_mount.wisp:1",
        scope: Some(SCOPE),
        tag,
        classes,
        toggles: &[],
        attributes: &[],
        style: None,
        bound: &[],
        winners: Winners::Unanalysed,
    }
}

pub(super) const fn element(key: &'static StyleKey) -> TemplateKind {
    TemplateKind::Element(TemplateElement {
        key,
        create: Create::Keyed,
        hover_fill: false,
        region_root: false,
        bound: &[],
        toggles: &[],
    })
}

pub(super) static ROW: StyleKey = key("div", &["row"]);
pub(super) static CELL: StyleKey = key("span", &["cell"]);

/// `<div class="row">` holding one member of `member`, which holds
/// `child` when given.
macro_rules! row_template {
    ($member:expr) => {
        Template {
            site: "crates/elements/tests/instance_mount.wisp",
            nodes: &[
                TemplateNode {
                    parent: None,
                    kind: element(&ROW),
                },
                TemplateNode {
                    parent: Some(0),
                    kind: element($member),
                },
            ],
        }
    };
    ($member:expr, $child:expr) => {
        Template {
            site: "crates/elements/tests/instance_mount.wisp",
            nodes: &[
                TemplateNode {
                    parent: None,
                    kind: element(&ROW),
                },
                TemplateNode {
                    parent: Some(0),
                    kind: element($member),
                },
                TemplateNode {
                    parent: Some(1),
                    kind: $child,
                },
            ],
        }
    };
}
pub(super) use row_template;

/// A plain row whose cell holds the record's first hole.
pub(super) static HOLE_ROW: Template = row_template!(&CELL, TemplateKind::Hole(0));
/// A plain row whose cell holds Hebrew text fixed in the markup.
pub(super) static HEBREW_ROW: Template = row_template!(&CELL, TemplateKind::Literal(HEBREW));

/// A member key with an empty class name: its shape refusal.
static SHAPE_REFUSED: StyleKey = key("span", &["cell", ""]);
pub(super) static SHAPE_REFUSED_ROW: Template = row_template!(&SHAPE_REFUSED);

/// Refused member keys at different depths, each with its own tag: a
/// member, its child and the member's later sibling, in preorder.
static REFUSED_B: StyleKey = key("b", &["cell", ""]);
static REFUSED_I: StyleKey = key("i", &["cell", ""]);
pub(super) static REFUSED_TREE_ROW: Template = Template {
    site: "crates/elements/tests/instance_mount.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&SHAPE_REFUSED),
        },
        TemplateNode {
            parent: Some(1),
            kind: element(&REFUSED_B),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&REFUSED_I),
        },
    ],
};

/// A member key with compiled winners, which a sheet added from Rust
/// makes the sheets refuse (`rust_sheets.rs` `keyed_refusal`).
static COMPILED: StyleKey = StyleKey {
    winners: Winners::Compiled(&NO_WINNERS),
    ..key("span", &["cell"])
};
static NO_WINNERS: KeyWinners = KeyWinners {
    sheets: &[],
    base: &[],
    conditional: &[],
    blocked_by: &[],
    own: None,
};
pub(super) static COMPILED_ROW: Template = row_template!(&COMPILED);

const BASE: &str = ".row { position: relative; height: 20px; } .cell { display: block; position: absolute; width: 10px; height: 10px; }";

pub(super) fn viewport() -> Viewport {
    Viewport {
        width: 200.0,
        height: 100.0,
        scale: 1.0,
    }
}

/// A record whose first hole shows `text`.
pub(super) fn record(text: &str) -> Record {
    RecordBuilder::new(1, 0).text(&text).finish()
}

/// A document with the base rules and selection on or off, no rows yet.
pub(super) fn document(selected: bool) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.select_compact(selected);
    doc.add_style(CompiledSheet::for_tests(SCOPE, BASE));
    doc
}

/// Mounts a row of `template` with `record` at the end of the body; its
/// root.
pub(super) fn mount(doc: &mut Document, template: &'static Template, record: Record) -> NodeId {
    let root = doc.mount_instance(template, record);
    let body = doc.body();
    doc.append(body, root);
    root
}

/// [`ROWS`] rows of `template`, each with `record`, selection on or off.
pub(super) fn page(
    template: &'static Template,
    record: &dyn Fn() -> Record,
    selected: bool,
) -> (Document, Vec<NodeId>) {
    let mut doc = document(selected);
    let roots = (0..ROWS)
        .map(|_| mount(&mut doc, template, record()))
        .collect();
    (doc, roots)
}

/// The template element after the root of the row at `root`: its
/// reserved id while compact, its node otherwise.
pub(super) fn member(doc: &Document, root: NodeId) -> NodeId {
    let reserved = doc.arena.get(root, "mount test").reserved_ids();
    reserved
        .first()
        .copied()
        .unwrap_or_else(|| doc.children(root)[0])
}

/// An update's errors, as `Debug` shows them, in order: the value the
/// two mounts must agree on.
pub(super) fn errors(doc: &mut Document) -> String {
    let errors: Vec<ElementError> = doc.update(viewport()).err().unwrap_or_default();
    format!("{errors:?}")
}
