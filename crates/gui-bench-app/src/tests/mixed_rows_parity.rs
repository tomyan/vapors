//! Mixed rows with their cells compact against the same rows mounted
//! node by node (the ordinary control), at each cell count and each
//! number of dynamic children: the same tree, boxes, scene, hits, focus,
//! checkboxes and accessibility snapshot after mounting and after each step that toggles,
//! edits, presses, ticks, focuses, hovers, removes and reinserts; and
//! removing every row frees every node it held, as the control does.

use super::mixed_support::{KINDS, MixedPage};

const FIX: &str = "a mixed row with compact cells differs from its rows of nodes \
                   (compiler codegen/instance_subtree_emit.rs, elements instance_*.rs); reproduce: \
                   cargo nextest run -p vapors-gui-bench-app mixed_rows_parity";

const ROWS: usize = 6;

/// One step, applied alike to the page and its control.
type Step = (&'static str, fn(&MixedPage, &MixedPage));

/// `class`'s centre on the control, pressed on `page`; nothing when the
/// control lays none out (a row kind without that child).
fn click_at(page: &MixedPage, control: &MixedPage, class: &str) {
    if let Some(point) = control.centre_of(class) {
        page.click(point);
    }
}

fn hover_at(page: &MixedPage, control: &MixedPage, class: &str) {
    if let Some(point) = control.centre_of(class) {
        page.point(point);
    }
}

fn with_signals(page: &MixedPage, change: impl Fn(&MixedPage)) {
    change(page);
    page.layout();
}

const STEPS: [Step; 11] = [
    ("hide the block", |page, _| {
        with_signals(page, |p| p.controls.shown.set(false));
    }),
    ("show the block", |page, _| {
        with_signals(page, |p| p.controls.shown.set(true));
    }),
    ("edit the label", |page, _| {
        with_signals(page, |p| p.controls.label.set("a longer label".to_owned()));
    }),
    ("press the button", |page, control| {
        click_at(page, control, "act");
    }),
    ("tick the checkbox", |page, control| {
        click_at(page, control, "tick");
    }),
    ("hover a cell", |page, control| {
        hover_at(page, control, "c2");
    }),
    ("tab", |page, _| page.key("Tab")),
    ("tab again", |page, _| page.key("Tab")),
    ("remove row 1", |page, _| {
        with_signals(page, |p| p.keys.update(|keys| keys.retain(|&k| k != 1)));
    }),
    ("reinsert row 1", |page, _| {
        with_signals(page, |p| p.keys.update(|keys| keys.insert(1, 1)));
    }),
    ("move row 0 last", |page, _| {
        with_signals(page, |p| p.keys.update(|keys| keys.rotate_left(1)));
    }),
];

#[test]
fn mixed_rows_draw_hit_and_focus_as_their_rows_of_nodes_through_each_step() {
    for kind in KINDS {
        // Given
        let (ours, control) = (
            MixedPage::mount(kind, ROWS, true),
            MixedPage::mount(kind, ROWS, false),
        );
        assert_eq!(ours.seen(), control.seen(), "{kind:?} mounted\n{FIX}");

        for (step, apply) in STEPS {
            // When
            apply(&ours, &control);
            apply(&control, &control);

            // Then
            assert_eq!(ours.seen(), control.seen(), "{kind:?} after {step}\n{FIX}");
        }
    }
}

#[test]
fn the_button_in_a_mixed_row_counts_its_presses_as_in_the_control() {
    for kind in KINDS.into_iter().filter(|kind| kind.dynamic > 0) {
        // Given
        let (ours, control) = (
            MixedPage::mount(kind, ROWS, true),
            MixedPage::mount(kind, ROWS, false),
        );

        // When
        click_at(&ours, &control, "act");
        click_at(&control, &control, "act");

        // Then
        let presses = |page: &MixedPage| page.controls.presses.get();
        assert_eq!(
            (presses(&ours), presses(&control)),
            (1, 1),
            "{kind:?}\n{FIX}"
        );
    }
}

/// Counts the document's nodes and reserved slots, which only the
/// node-free feature's probes read (`Document::live_nodes`,
/// `Document::reserved_slots`); the unit tier runs this test
/// with it (xtask `steps_node_free.rs`).
#[cfg(feature = "e712-node-free")]
#[test]
fn removing_every_mixed_row_frees_every_node_it_held() {
    for kind in KINDS {
        for instances in [true, false] {
            // Given
            let empty = MixedPage::mount(kind, 0, instances);
            let page = MixedPage::mount(kind, ROWS, instances);

            // When
            page.keys.set(Vec::new());
            page.layout();

            // Then: the nodes and the slots reserved for node-free
            // members, which the live count leaves out
            let nodes = |page: &MixedPage| {
                let doc = page.dom.borrow();
                (doc.live_nodes(), doc.reserved_slots())
            };
            assert_eq!(
                nodes(&page),
                nodes(&empty),
                "{kind:?} instances {instances}\n{FIX}"
            );
        }
    }
}
