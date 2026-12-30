//! Selection at mount (N1 S2, §3.1): a template with a tag outside the
//! plain allowlist (E1), or right-to-left text in a literal or a hole
//! (E9), mounts ordinary, and its update reports what selection off
//! reports; the allowlist is the compiler's.

use vapors_dom::Dom;
use vapors_dom::instance::{Template, TemplateNode};

use super::COMPACT_TAGS;
use super::mount_page::{
    CELL, FIX, HEBREW, HEBREW_ROW, HOLE_ROW, ROW, ROWS, element, errors, key, member, page, record,
    row_template,
};

#[test]
fn the_runtime_allowlist_is_the_compilers_plain_tags() {
    // Given: the compiler's list, read from its source
    let source = include_str!("../../compiler/src/codegen/instance_judge.rs");
    let start = source
        .find("const PLAIN_TAGS")
        .expect("the compiler names PLAIN_TAGS");
    let list = &source[start..];
    let list = &list[list.find("= [").expect("its value")..list.find("];").expect("its end")];
    let compilers: Vec<&str> = list.split('"').skip(1).step_by(2).collect();

    // Then
    assert_eq!(COMPACT_TAGS.to_vec(), compilers, "{FIX}");
}

static IMG: vapors_dom::StyleKey = key("img", &["cell"]);
static SVG: vapors_dom::StyleKey = key("svg", &["cell"]);
static SURFACE: vapors_dom::StyleKey = key("gpu-surface", &["cell"]);
static INPUT: vapors_dom::StyleKey = key("input", &["cell"]);
static BUTTON: vapors_dom::StyleKey = key("button", &["cell"]);
static LINK: vapors_dom::StyleKey = key("a", &["cell"]);
static IMG_ROW: Template = row_template!(&IMG);
static SVG_ROW: Template = row_template!(&SVG);
static SURFACE_ROW: Template = row_template!(&SURFACE);
static INPUT_ROW: Template = row_template!(&INPUT);
static BUTTON_ROW: Template = row_template!(&BUTTON);
static LINK_ROW: Template = row_template!(&LINK);
/// An img under a plain member: E1 judges every node, not the root's
/// children alone.
static IMG_GRANDCHILD_ROW: Template = row_template!(&CELL, element(&IMG));
/// Hebrew text in the member after a plain one.
static HEBREW_SIBLING_ROW: Template = Template {
    site: "crates/elements/tests/instance_mount.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&CELL),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&CELL),
        },
        TemplateNode {
            parent: Some(2),
            kind: vapors_dom::instance::TemplateKind::Literal(HEBREW),
        },
    ],
};
/// A plain member under a root outside the allowlist.
static BUTTON_ROOT: vapors_dom::StyleKey = key("button", &["row"]);
static BUTTON_ROOT_ROW: Template = Template {
    site: "crates/elements/tests/instance_mount.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&BUTTON_ROOT),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&CELL),
        },
    ],
};

#[test]
fn a_template_with_a_tag_outside_the_allowlist_mounts_ordinary() {
    let templates: [(&str, &'static Template); 8] = [
        ("img member", &IMG_ROW),
        ("svg member", &SVG_ROW),
        ("gpu-surface member", &SURFACE_ROW),
        ("input member", &INPUT_ROW),
        ("button member", &BUTTON_ROW),
        ("a member", &LINK_ROW),
        ("button root", &BUTTON_ROOT_ROW),
        ("img grandchild", &IMG_GRANDCHILD_ROW),
    ];
    for (case, template) in templates {
        mounted_ordinary(template, &|| record(""), case);
    }
}

#[test]
fn a_template_with_right_to_left_text_in_a_literal_or_a_hole_mounts_ordinary() {
    mounted_ordinary(&HEBREW_ROW, &|| record(""), "Hebrew literal");
    mounted_ordinary(&HOLE_ROW, &|| record(HEBREW), "Hebrew hole");
    mounted_ordinary(
        &HEBREW_SIBLING_ROW,
        &|| record(""),
        "Hebrew in a later sibling",
    );
}

/// `template`'s rows, each with `record`, mount ordinary with selection
/// on, nothing reserved, and the update reports what selection off does.
pub(super) fn mounted_ordinary(
    template: &'static Template,
    record: &dyn Fn() -> vapors_dom::instance::Record,
    case: &str,
) {
    // Given
    let (mut ours, _) = page(template, record, true);
    let (mut theirs, _) = page(template, record, false);

    // When
    let (our_errors, their_errors) = (errors(&mut ours), errors(&mut theirs));

    // Then
    let counts = |doc: &crate::document::Document| {
        let c = doc.compact_counts();
        (c.instances, c.mounted, c.refused_mount, c.live)
    };
    assert_eq!(
        counts(&ours),
        (ROWS, 0, ROWS, 0),
        "{case}: refused at mount\n{FIX}"
    );
    assert_eq!(
        counts(&theirs),
        (ROWS, 0, 0, 0),
        "{case}: selection off\n{FIX}"
    );
    assert_eq!(ours.arena.reserved(), 0, "{case}: reserved ids\n{FIX}");
    assert_eq!(our_errors, their_errors, "{case}: errors\n{FIX}");
}

#[test]
fn a_plain_row_with_a_left_to_right_hole_mounts_compact() {
    // Given: the control for the cases above
    let (mut doc, _) = page(&HOLE_ROW, &|| record("Ada"), true);

    // When
    let errors = errors(&mut doc);

    // Then
    assert_eq!(errors, "[]", "{FIX}");
    let c = doc.compact_counts();
    assert_eq!(
        (c.instances, c.mounted, c.refused_mount, c.live),
        (ROWS, ROWS, 0, ROWS),
        "{FIX}"
    );
}

#[test]
fn a_compact_rows_hole_set_to_right_to_left_text_is_refused_as_with_selection_off() {
    // Given: rows with a left-to-right name, updated
    let pages = [true, false].map(|selected| {
        let (mut doc, roots) = page(&HOLE_ROW, &|| record("Ada"), selected);
        doc.update(super::mount_page::viewport()).expect("updates");
        (doc, roots)
    });

    // When: the first row's name becomes Hebrew
    let [ours, theirs] = pages.map(|(mut doc, roots)| {
        let cell = member(&doc, roots[0]);
        let text = if doc.is_node_free(roots[0]) {
            doc.arena.get(roots[0], "mount test").reserved_ids()[1]
        } else {
            doc.children(cell)[0]
        };
        doc.set_text(text, HEBREW);
        let errors = errors(&mut doc);
        (errors, doc.compact_counts())
    });

    // Then: the row was made ordinary, and the refusal is the ordinary one
    assert_eq!(ours.1.materialised_by_mutation, 1, "{FIX}");
    assert_ne!(theirs.0, "[]", "the control refuses the text");
    assert_eq!(ours.0, theirs.0, "{FIX}");
}
