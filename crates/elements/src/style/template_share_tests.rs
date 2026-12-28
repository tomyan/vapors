//! The template elements' table (`template_share.rs`) finds what was
//! kept for inputs equal in every field and nothing for inputs that
//! differ in any one; it holds no style alive, and drops an entry once a
//! style it names has gone.

use std::rc::Rc;

use vapors_dom::instance::{Create, Record, RecordBuilder, Template, TemplateElement};
use vapors_dom::{BoundProperty, BoundValue, Rgba, StyleKey};
use vapors_text::FontSystem;

use super::{Decided, ElementInputs, TemplateShare};
use crate::document::Document;
use crate::style::{Counted, Used};
use crate::update::Viewport;

static KEY: StyleKey = StyleKey {
    site: "template_share_tests.rs:key",
    scope: None,
    tag: "div",
    classes: &["cell"],
    toggles: &["on", "off"],
    attributes: &[],
    style: None,
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};

/// Reads toggle slots 0 and 1 and bound slots 0 and 1; slot 2 of each is
/// another element's.
static ELEMENT: TemplateElement = TemplateElement {
    key: &KEY,
    create: Create::Keyed,
    hover_fill: false,
    region_root: false,
    bound: &[
        (BoundProperty::Width, 0),
        (BoundProperty::BackgroundColor, 1),
    ],
    toggles: &[("on", 0), ("off", 1)],
};

static ONE: Template = Template {
    site: "template_share_tests.rs:one",
    nodes: &[],
};
static OTHER: Template = Template {
    site: "template_share_tests.rs:other",
    nodes: &[],
};

const VIEWPORT: Viewport = Viewport {
    width: 200.0,
    height: 100.0,
    scale: 1.0,
};

const COLOUR: BoundValue = BoundValue::Color(Rgba::rgb(1, 2, 3));

/// Two elements' kept computed and used styles, distinct, from an
/// updated page.
fn styles() -> [(Rc<Counted>, Rc<Used>); 2] {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    doc.update(VIEWPORT).expect("updates");
    let kept = doc.kept.as_ref().expect("updated");
    [doc.root(), body].map(|node| {
        let computed = Rc::clone(kept.styles.rc(node).expect("styled"));
        (computed, Rc::clone(kept.used.get(&node).expect("used")))
    })
}

fn record(toggles: [bool; 3], bound: [BoundValue; 3]) -> Record {
    let builder = bound
        .iter()
        .fold(RecordBuilder::new(0, 3), |b, value| b.bound(*value));
    toggles.iter().fold(builder, |b, on| b.toggle(*on)).finish()
}

fn base() -> Record {
    record(
        [true, false, false],
        [BoundValue::Length(4.0), COLOUR, BoundValue::Length(9.0)],
    )
}

fn inputs<'a>(parent: &'a (Rc<Counted>, Rc<Used>), record: &'a Record) -> ElementInputs<'a> {
    ElementInputs {
        template: &ONE,
        index: 1,
        element: &ELEMENT,
        parent: (Some(&parent.0), Some(&parent.1)),
        scale: VIEWPORT.scale,
        record,
    }
}

#[test]
fn equal_inputs_find_the_styles_kept_for_them() {
    // Given: another row's record, equal in the element's slots and not
    // in another element's
    let [parent, styled] = styles();
    let (kept, other_row) = (
        base(),
        record(
            [true, false, true],
            [BoundValue::Length(4.0), COLOUR, BoundValue::Length(1.0)],
        ),
    );
    let mut table = TemplateShare::default();

    // When
    table.insert(&inputs(&parent, &kept), &styled.0, &styled.1);

    // Then
    let (computed, used) = table.get(&inputs(&parent, &other_row)).expect("found");
    assert!(Rc::ptr_eq(&computed, &styled.0) && Rc::ptr_eq(&used, &styled.1));
}

/// Asserts that each of `cases` compares unequal to `kept`, whatever
/// bucket the hash chooses, and finds nothing in a table holding `kept`.
fn assert_none_found(
    kept: &ElementInputs<'_>,
    styled: &(Rc<Counted>, Rc<Used>),
    cases: &[(&str, ElementInputs<'_>)],
) {
    let mut table = TemplateShare::default();
    table.insert(kept, &styled.0, &styled.1);
    let owned = kept.owned();
    for (name, inputs) in cases {
        assert!(!inputs.is(&owned), "{name} differs, yet compares equal");
        assert!(table.get(inputs).is_none(), "{name} differs, yet found");
    }
}

#[test]
fn inputs_differing_in_the_template_the_parent_or_the_scale_find_nothing() {
    // Given
    let [parent, other] = styles();
    let base = base();
    let kept = inputs(&parent, &base);
    let parents = |parent| ElementInputs { parent, ..kept };

    // When
    let cases = [
        (
            "the template",
            ElementInputs {
                template: &OTHER,
                ..kept
            },
        ),
        ("the index", ElementInputs { index: 2, ..kept }),
        (
            "the parent's style",
            parents((Some(&other.0), Some(&parent.1))),
        ),
        (
            "the parent's used style",
            parents((Some(&parent.0), Some(&other.1))),
        ),
        ("no parent used style", parents((Some(&parent.0), None))),
        ("the scale", ElementInputs { scale: 2.0, ..kept }),
    ];

    // Then
    assert_none_found(&kept, &other, &cases);
}

#[test]
fn inputs_differing_in_one_of_the_elements_own_slots_find_nothing() {
    // Given
    let [parent, other] = styles();
    let base = base();
    let kept = inputs(&parent, &base);
    let (four, nine) = (BoundValue::Length(4.0), BoundValue::Length(9.0));
    let on = [true, false, false];
    let records = [
        (
            "a toggle",
            record([true, true, false], [four, COLOUR, nine]),
        ),
        (
            "a length",
            record(on, [BoundValue::Length(5.0), COLOUR, nine]),
        ),
        (
            "a colour",
            record(on, [four, BoundValue::Color(Rgba::rgb(1, 2, 4)), nine]),
        ),
        (
            "a length for a colour",
            record(on, [four, BoundValue::Length(0.0), nine]),
        ),
    ];

    // When
    let cases: Vec<_> = records
        .iter()
        .map(|(name, record)| (*name, ElementInputs { record, ..kept }))
        .collect();

    // Then
    assert_none_found(&kept, &other, &cases);
}

#[test]
fn a_negative_zero_length_is_not_taken_for_zero() {
    // Given: equal as numbers and, for a length, in the declaration made
    // from them; different as bits, which the table compares: a miss
    // here costs one styling and never a wrong style
    let [parent, other] = styles();
    let nine = BoundValue::Length(9.0);
    let zero = record(
        [true, false, false],
        [BoundValue::Length(0.0), COLOUR, nine],
    );
    let negative = record(
        [true, false, false],
        [BoundValue::Length(-0.0), COLOUR, nine],
    );
    let kept = inputs(&parent, &zero);

    // When
    let cases = [(
        "a negative zero",
        ElementInputs {
            record: &negative,
            ..kept
        },
    )];

    // Then
    assert_none_found(&kept, &other, &cases);
}

#[test]
fn the_table_holds_no_style_alive_and_a_sweep_drops_an_entry_whose_style_went() {
    // Given
    let [parent, held] = styles();
    let gone = styles()[1].clone();
    let (base, other) = (
        base(),
        record([false; 3], [BoundValue::Length(1.0), COLOUR, COLOUR]),
    );
    let mut table = TemplateShare::default();
    table.insert(&inputs(&parent, &base), &held.0, &held.1);
    table.insert(&inputs(&parent, &other), &gone.0, &gone.1);
    let weak = Rc::downgrade(&gone.0);

    // When
    drop(gone);
    table.sweep();

    // Then
    assert_eq!(weak.strong_count(), 0, "the table held a style alive");
    assert_eq!(table.len(), 1);
    assert!(table.get(&inputs(&parent, &base)).is_some());
    assert!(table.get(&inputs(&parent, &other)).is_none());
}

#[test]
fn a_sweep_drops_an_entry_whose_parent_went() {
    // Given
    let [held, _] = styles();
    let parent = styles()[0].clone();
    let base = base();
    let mut table = TemplateShare::default();
    table.insert(&inputs(&parent, &base), &held.0, &held.1);

    // When
    drop(parent);
    table.sweep();

    // Then
    assert_eq!(table.len(), 0);
}

#[test]
fn a_cleared_table_holds_no_entry_and_no_decision() {
    // Given
    let [parent, styled] = styles();
    let base = base();
    let mut table = TemplateShare::default();
    table.insert(&inputs(&parent, &base), &styled.0, &styled.1);
    table.decide(1, Decided::Alone);

    // When
    table.clear();

    // Then
    assert_eq!((table.len(), table.decision(1)), (0, None));
}
