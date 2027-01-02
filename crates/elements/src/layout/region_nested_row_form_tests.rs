//! A compact row whose root the compiler marks a region root and whose
//! children are leaves of text, so the row program answers it
//! (`layout/region_row.rs`): its record names each member by template
//! element and reserved id, as the nested tree's record does
//! (`layout/region_nested_row.rs` `row_record`), so the debug build's
//! fresh check holds and it paints and hits as the same rows with
//! selection off. Before that the program named each member by the
//! root, which a compact root in this form first met when the compiler
//! gave subtrees of a component templates of their own.

use vapors_dom::instance::{
    Create, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{CompiledSheet, Dom, NodeId, StyleKey};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

const FIX: &str = "see crates/elements/src/layout/region_nested_row.rs (row_record names a node-free root's members); \
    reproduce: cargo nextest run -p vapors-elements row_part::form_tests";
const SCOPE: &str = "vapors-elements/tests/instance_row_form.wisp";
const ROWS: usize = 3;

static ROW: StyleKey = key("crates/elements/tests/instance_row_form.wisp:1", &["frow"]);
static LABEL: StyleKey = key(
    "crates/elements/tests/instance_row_form.wisp:2",
    &["flabel"],
);
static VALUE: StyleKey = key(
    "crates/elements/tests/instance_row_form.wisp:3",
    &["fvalue"],
);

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

const fn element(key: &'static StyleKey, region_root: bool) -> TemplateKind {
    TemplateKind::Element(TemplateElement {
        key,
        create: Create::Keyed,
        hover_fill: false,
        region_root,
        bound: &[],
        toggles: &[],
    })
}

/// `<div class="frow"(region root)><div class="flabel">Exposure</div><div class="fvalue">+0.35 EV</div></div>`
static TEMPLATE: Template = Template {
    site: "crates/elements/tests/instance_row_form.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW, true),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&LABEL, false),
        },
        TemplateNode {
            parent: Some(1),
            kind: TemplateKind::Literal("Exposure"),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&VALUE, false),
        },
        TemplateNode {
            parent: Some(3),
            kind: TemplateKind::Literal("+0.35 EV"),
        },
    ],
};

const CSS: &str = ".frow { display: flex; } .flabel { background-color: rgb(238 238 238); }";

const VIEWPORT: Viewport = Viewport {
    width: 240.0,
    height: 120.0,
    scale: 1.0,
};

/// [`ROWS`] rows with selection on or off, updated.
fn page(selected: bool) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.select_compact(selected);
    doc.add_style(CompiledSheet::for_tests(SCOPE, CSS));
    let body = doc.body();
    for _ in 0..ROWS {
        let root = doc.mount_instance(&TEMPLATE, RecordBuilder::new(0, 0).finish());
        doc.append(body, root);
    }
    doc.update(VIEWPORT).expect("the page updates");
    doc
}

fn scene(doc: &Document) -> String {
    format!("{:?}", doc.painted().expect("updated").scene().to_scene())
}

/// What each point of a grid hits: its class, or nothing.
fn hits(doc: &Document) -> Vec<Option<String>> {
    let painted = doc.painted().expect("updated");
    let class = |node: NodeId| doc.attribute(node, "class").map(str::to_owned);
    let centres = |count: u8| (0..count).map(|at| f32::from(at) * 10.0 + 5.0);
    let points = centres(24).flat_map(|x| centres(12).map(move |y| [x, y]));
    points
        .map(|point| painted.hit(point).and_then(class))
        .collect()
}

#[test]
fn compact_rows_in_the_row_programs_form_paint_and_hit_as_with_selection_off() {
    // Given
    let control = page(false);

    // When: the row program writes each compact root's record
    let ours = page(true);

    // Then
    let counts = ours.compact_counts();
    assert_eq!((counts.live, counts.refused_style), (ROWS, 0), "{FIX}");
    assert_eq!(scene(&ours), scene(&control), "{FIX}");
    assert_eq!(hits(&ours), hits(&control), "{FIX}");
}
