//! The row bound (`row_bound.rs`) against its
//! shadow (`layout/row_shadow.rs`): wherever the bound answers, no
//! descendant box and no text ink of the full layout lies outside it;
//! where it cannot answer it refuses, and says why.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::RowActual;
use super::{Refused, RowBound};
use crate::update::Viewport;

const FIX: &str = "the row bound must hold every descendant box and text ink of the full layout, \
    or refuse (row_bound.rs); reproduce: cargo test -p vapors-elements row_bound";

/// Float rounding in the comparison, CSS pixels; the bound adds none.
const ROUNDING: f32 = 0.01;

enum Spec {
    El(&'static str, Vec<Spec>),
    Tx(&'static str),
}
use Spec::{El, Tx};

fn viewport(scale: f32) -> Viewport {
    Viewport {
        width: 300.0,
        height: 200.0,
        scale,
    }
}

fn build(doc: &mut Document, parent: NodeId, spec: &Spec) -> NodeId {
    match spec {
        Tx(text) => {
            let node = doc.create_text(text);
            doc.append(parent, node);
            node
        }
        El(class, children) => {
            let node = doc.create_element("div");
            doc.set_attribute(node, "class", class);
            doc.append(parent, node);
            for child in children {
                build(doc, node, child);
            }
            node
        }
    }
}

/// The bundle alone, as the corpus pages lay out.
fn fonts() -> FontSystem {
    FontSystem::bundle_only()
}

/// A page of `rows` under body styled by `css`, updated at `scale`.
fn page(css: &str, scale: f32, rows: &[Spec]) -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(fonts());
    let body = doc.body();
    let rows = rows.iter().map(|row| build(&mut doc, body, row)).collect();
    doc.add_stylesheet("page.css", css).expect("parses");
    doc.update(viewport(scale)).expect("updates");
    (doc, rows)
}

/// The bound and the shadow of `row`; panics when the bound answers and
/// the full layout reaches outside it.
fn checked(doc: &mut Document, row: NodeId, what: &str) -> Result<(RowBound, RowActual), Refused> {
    let bound = doc.row_bound(row);
    let actual = doc.row_actual(row).expect("the row has a box");
    let bound = bound?;
    let holds = |outer: [f32; 2], inner: [f32; 2]| {
        outer[0] <= inner[0] + ROUNDING && outer[1] >= inner[1] - ROUNDING
    };
    assert!(
        (bound.height - actual.height).abs() <= ROUNDING
            && holds(bound.boxes, actual.boxes)
            && holds(bound.ink, actual.ink),
        "{what}: bound {bound:?} does not hold {actual:?}; {FIX}"
    );
    Ok((bound, actual))
}

const ORDER_CSS: &str = "
    .order-row { position: relative; height: 52px; box-sizing: border-box; border-bottom: 1px solid #f3f4f6; }
    .cell { position: absolute; top: 0; height: 51px; display: flex; align-items: center; }
    .c-number { left: 24px; font-size: 14px; }
    .c-customer { left: 140px; gap: 12px; font-size: 14px; }
    .c-status { left: 440px; }
    .c-progress { left: 600px; }
    .c-amount { left: 848px; width: 120px; justify-content: flex-end; font-size: 14px; font-weight: 600; }
    .order-avatar { flex: none; width: 28px; height: 28px; border-radius: 14px; font-size: 11px; font-weight: 600; display: flex; align-items: center; justify-content: center; }
    .pill { height: 22px; padding: 0 10px; border-radius: 11px; font-size: 12px; font-weight: 600; display: flex; align-items: center; }
    .track { position: relative; width: 120px; height: 6px; border-radius: 3px; }
    .fill { position: absolute; left: 0; top: 0; height: 6px; width: 40px; }
";

fn order_row() -> Spec {
    El(
        "order-row",
        vec![
            El("cell c-number", vec![El("", vec![Tx("#10200")])]),
            El(
                "cell c-customer",
                vec![
                    El("order-avatar", vec![Tx("AB")]),
                    El("", vec![Tx("Alice Baker")]),
                ],
            ),
            El("cell c-status", vec![El("pill", vec![Tx("Refunded")])]),
            El("cell c-progress", vec![El("track", vec![El("fill", vec![])])]),
            El("cell c-amount", vec![El("", vec![Tx("$1,234.56")])]),
        ],
    )
}

#[test]
fn an_order_rows_descendant_boxes_are_bound_within_its_own_box_at_each_scale() {
    for scale in [1.0, 2.0, 3.0] {
        // Given
        let (mut doc, rows) = page(ORDER_CSS, scale, &[order_row()]);

        // When
        let (bound, actual) = checked(&mut doc, rows[0], "order row").expect("in the form");

        // Then
        assert_eq!(bound.boxes, [0.0, 52.0], "scale {scale}; {FIX}");
        assert_eq!(actual.count, 17, "13 elements less the row, and 5 texts");
    }
}

/// Texts with break opportunities other than spaces, and without.
const TEXTS: [&str; 14] = [
    "alpha beta gamma delta",
    "$1,234.56",
    "a-b-c-d-e",
    "path/to/some/file.txt",
    "first.last@example.com",
    "https://example.com/a/b?c=d&e=f",
    "one\u{a0}two\u{a0}three",
    "soft\u{ad}hyphen\u{ad}here",
    "x\u{200b}y\u{200b}z",
    "100% (approx.) [see] {note}",
    "a  b\tc\nd",
    "em\u{2014}dash\u{2013}en",
    "...!!!???",
    "word",
];

#[test]
fn a_text_in_a_box_one_pixel_wide_breaks_into_no_more_lines_than_its_bound_holds() {
    // Given: each text alone in a centred cell 1 px wide, so it breaks
    // at every opportunity
    let css = ".r { position: relative; height: 40px; }
        .c { position: absolute; top: 0; height: 40px; width: 1px; display: flex; align-items: center; }";
    let rows: Vec<Spec> = TEXTS
        .iter()
        .map(|text| El("r", vec![El("c", vec![El("", vec![Tx(text)])])]))
        .collect();
    let (mut doc, nodes) = page(css, 1.0, &rows);

    // When
    let results: Vec<_> = nodes
        .iter()
        .zip(TEXTS)
        .map(|(&row, text)| (text, checked(&mut doc, row, text)))
        .collect();

    // Then: the plain ones are answered, and the first did wrap
    let answered = results.iter().filter(|(_, result)| result.is_ok()).count();
    eprintln!("row bound narrow texts: {answered} of {} answered", results.len());
    for (text, result) in &results {
        eprintln!("  {text:?}: {:?}", result.as_ref().map(|(b, a)| (b.ink, a.most_lines)));
    }
    let (_, first) = &results[0];
    assert_eq!(first.as_ref().expect("ASCII words").1.most_lines, 4, "{FIX}");
    assert!(results[1].1.is_ok() && results[13].1.is_ok(), "{FIX}");
}

#[test]
fn a_character_no_bundled_face_maps_is_refused_with_and_without_a_fallback_font() {
    const CJK: &[u8] = include_bytes!("../../text/fonts/test/DroidSansFallback-subset-6F22.ttf");
    for registered in [false, true] {
        // Given
        let css = ".r { position: relative; height: 40px; }";
        let mut doc = Document::new(FontSystem::bundle_only());
        if registered {
            assert_eq!(doc.fonts.register_fallback(CJK.to_vec(), *b"Hani"), 1);
        }
        let body = doc.body();
        let row = build(&mut doc, body, &El("r", vec![El("", vec![Tx("a\u{6f22}b")])]));
        doc.add_stylesheet("page.css", css).expect("parses");
        doc.update(viewport(1.0)).expect("updates");

        // When
        let bound = doc.row_bound(row);

        // Then
        assert_eq!(bound, Err("a character a bundled face does not map"), "{FIX}");
    }
}

#[test]
fn a_subtree_outside_the_form_is_refused_with_its_reason() {
    let cases: [(&str, &str); 9] = [
        (".x { overflow: hidden; }", "a clip or scroll container below the row"),
        (".x { overflow-y: auto; height: 10px; }", "a clip or scroll container below the row"),
        (".x { outline: 2px solid #000; }", "an outline or a shadow"),
        (".x { box-shadow: 0 4px 8px #000; }", "an outline or a shadow"),
        (".x { display: flex; flex-direction: column; }", "a column or wrapping flex container"),
        (".x { display: flex; flex-wrap: wrap; }", "a column or wrapping flex container"),
        (".x { margin-top: -4px; }", "a margin that is auto, negative or not pixels"),
        (".x { height: 50%; }", "a height that is not pixels"),
        (".x { position: relative; top: 3px; }", "a relative box moved by an inset"),
    ];
    for (css, reason) in cases {
        // Given
        let css = format!(".r {{ position: relative; height: 40px; }} {css}");
        let (doc, rows) = page(&css, 1.0, &[El("r", vec![El("x", vec![Tx("text")])])]);

        // When
        let bound = doc.row_bound(rows[0]);

        // Then
        assert_eq!(bound, Err(reason), "{css}; {FIX}");
    }
}

#[test]
fn a_row_holding_an_element_another_reader_finds_by_its_box_is_refused() {
    let cases = [
        ("role", "button", "an element with an accessibility role"),
        ("tabindex", "0", "an element that can take focus"),
    ];
    for (name, value, reason) in cases {
        // Given: a row the bound answers
        let css = ".r { position: relative; height: 40px; }";
        let (mut doc, rows) = page(css, 1.0, &[El("r", vec![El("x", vec![Tx("text")])])]);
        assert!(doc.row_bound(rows[0]).is_ok(), "{FIX}");

        // When
        let cell = doc.children(rows[0])[0];
        doc.set_attribute(cell, name, value);
        doc.update(viewport(1.0)).expect("updates");

        // Then
        assert_eq!(doc.row_bound(rows[0]), Err(reason), "{name}; {FIX}");
    }
}

#[test]
fn a_bound_evaluated_again_after_each_mutation_holds_the_new_layout() {
    // Given
    let css = format!("{ORDER_CSS} .tall {{ height: 80px; }} .w1 {{ width: 1px; }}");
    let (mut doc, rows) = page(&css, 1.0, &[order_row()]);
    let row = rows[0];
    let before = checked(&mut doc, row, "before").expect("in the form").0;
    let customer = doc.arena.each_child(row).nth(1).expect("the customer cell");
    let name = doc.arena.each_child(customer).nth(1).expect("the name");
    let text = doc.arena.each_child(name).next().expect("its text");

    // When: a longer name in a narrower cell, then a taller avatar, then
    // a new child, then the child removed
    doc.set_text(text, "Alice Baker Charles Dunn Edwards Fox Green");
    doc.set_attribute(customer, "class", "cell c-customer w1");
    doc.update(viewport(1.0)).expect("updates");
    let (longer, actual) = checked(&mut doc, row, "longer name").expect("in the form");
    let avatar = doc.arena.each_child(customer).next().expect("the avatar");
    doc.set_attribute(avatar, "class", "order-avatar tall");
    doc.update(viewport(1.0)).expect("updates");
    let taller = checked(&mut doc, row, "taller avatar").expect("in the form").0;
    let added = build(&mut doc, customer, &El("tall", vec![]));
    doc.update(viewport(1.0)).expect("updates");
    checked(&mut doc, row, "added child").expect("in the form");
    doc.remove(added);
    doc.set_attribute(avatar, "class", "order-avatar");
    doc.set_attribute(customer, "class", "cell c-customer");
    doc.set_text(text, "Alice Baker");
    doc.update(viewport(1.0)).expect("updates");
    let after = checked(&mut doc, row, "restored").expect("in the form").0;

    // Then: the name wrapped past the row, the avatar reached past it,
    // and the restored row has its first bound
    assert_eq!(actual.most_lines, 7, "{FIX}");
    assert!(longer.boxes[1] > 52.0 && taller.boxes[0] < 0.0, "{longer:?} {taller:?}; {FIX}");
    assert_eq!(before, after, "{FIX}");
}

#[path = "row_bound_sweep_tests.rs"]
mod sweep;
