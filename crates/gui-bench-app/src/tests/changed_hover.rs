//! Paint receipts on the two benchmark scenarios' authored hover rows: a
//! move between two rows reports exactly their two fills, and neither a
//! paint skipped between draws, a new element, nor a text edit in place
//! is certified.
use std::{cell::RefCell, rc::Rc};

use vapors_dom::Dom;
use vapors_elements::Document;

/// Rows mounted: enough that the three hovered rows exist below the
/// first one's y, fewer than the benchmark's (3000 and 1,000,000) to keep
/// the tests cheap. The receipt does not depend on the count.
const APP_ROWS: usize = 20;
const LIST_ROWS: usize = 1000;

struct Scenario {
    document: Rc<RefCell<Document>>,
    update: Box<dyn Fn()>,
    /// The y of the first hovered row's middle; rows are 52 px apart.
    row: f32,
}

impl Scenario {
    /// Moves the pointer to `y`, updates, and returns the paint's revision.
    fn hover(&self, y: f32) -> u64 {
        Document::pointer_moved(&self.document, [760., y]);
        (self.update)();
        let doc = self.document.borrow();
        doc.painted()
            .unwrap()
            .paint_epoch()
            .expect("a paint on a hover row is tracked")
    }

    fn certified_since(&self, revision: u64) -> Option<usize> {
        let doc = self.document.borrow();
        doc.painted()
            .unwrap()
            .changed_fills(revision)
            .map(<[_]>::len)
    }

    /// The computed background of `node`, as `to_css` writes it.
    fn computed_background(&self, node: vapors_dom::NodeId) -> String {
        let doc = self.document.borrow();
        let style = doc.computed_style(node).expect("a row is styled");
        style
            .get_by_name("background-color")
            .expect("background-color is a property")
            .to_css()
    }

    /// The computed background of the node at `y` and of each of its
    /// ancestors, so a site's colour can be found as it was before a move.
    fn backgrounds_at(&self, y: f32) -> Vec<(vapors_dom::NodeId, String)> {
        let doc = self.document.borrow();
        let mut node = doc.painted().unwrap().hit([760., y]);
        let mut shown = Vec::new();
        while let Some(n) = node {
            if doc.computed_style(n).is_some() {
                shown.push((n, self.computed_background(n)));
            }
            node = doc.parent(n);
        }
        shown
    }

    /// The hover-fill site under the pointer.
    fn site(&self) -> vapors_dom::NodeId {
        let doc = self.document.borrow();
        doc.hover_fill_box()
            .expect("the pointer is on a hover row")
            .0
    }
}

fn scenarios() -> [Scenario; 2] {
    let app = Rc::new(super::support::with_rows(APP_ROWS));
    let list = Rc::new(super::list_support::list_of(LIST_ROWS));
    [
        Scenario {
            document: app.document.clone(),
            update: Box::new(move || super::support::refresh(&app)),
            row: 674.,
        },
        Scenario {
            document: list.document.clone(),
            update: Box::new(move || super::list_support::frame(&list)),
            row: 122.,
        },
    ]
}

#[test]
fn a_move_between_two_hover_rows_reports_exactly_their_two_fills() {
    for s in scenarios() {
        // Given
        s.hover(s.row);
        let drawn = s.hover(s.row + 104.);
        let left = s.site();
        let shown_before = s.backgrounds_at(s.row + 104.).into_iter();
        let shown_before: Vec<_> = shown_before.chain(s.backgrounds_at(s.row + 52.)).collect();
        // When
        s.hover(s.row + 52.);
        // Then: the left row and the entered row, each with a new fill
        let entered = s.site();
        let doc = s.document.borrow();
        let fills = doc
            .painted()
            .unwrap()
            .changed_fills(drawn)
            .expect("certified");
        let mut nodes: Vec<_> = fills.iter().map(|f| f.node).collect();
        nodes.sort();
        let mut expected = vec![left, entered];
        expected.sort();
        assert_eq!(nodes, expected, "row y={}", s.row);
        for f in fills {
            let shown = s.computed_background(f.node);
            assert_eq!(
                css(f.after),
                shown,
                "row y={}: after is the fill now shown",
                s.row
            );
            let was = shown_before.iter().find(|(node, _)| *node == f.node);
            assert_eq!(
                Some(css(f.before)),
                was.map(|(_, shown)| shown.clone()),
                "row y={}: before is the fill shown before the move",
                s.row
            );
        }
    }
}

#[test]
fn a_paint_skipped_between_draws_is_not_certified() {
    for s in scenarios() {
        // Given
        let drawn = s.hover(s.row);
        s.hover(s.row + 104.);
        // When
        s.hover(s.row + 52.);
        // Then
        assert_eq!(s.certified_since(drawn), None, "row y={}", s.row);
    }
}

#[test]
fn an_element_added_with_a_hover_move_is_not_certified() {
    for s in scenarios() {
        // Given
        s.hover(s.row);
        let drawn = s.hover(s.row + 104.);
        let mut doc = s.document.borrow_mut();
        let (body, overlay) = (doc.body(), doc.create_element("div"));
        doc.set_attribute(overlay, "style", "position:absolute;top:32px;left:32px;width:80px;height:40px;background-color:#fff;box-shadow:0 8px 5px #000;");
        doc.append(body, overlay);
        drop(doc);
        // When
        s.hover(s.row);
        // Then
        assert_eq!(s.certified_since(drawn), None, "row y={}", s.row);
    }
}

#[test]
fn a_text_edit_in_the_hovered_row_with_a_hover_move_is_not_certified() {
    for s in scenarios() {
        // Given: the second row hovered, its first text edited in place
        s.hover(s.row);
        let drawn = s.hover(s.row + 104.);
        let mut doc = s.document.borrow_mut();
        let (row, _) = doc.hover_fill_box().expect("a hovered row");
        let text = first_text(&doc, row).expect("the row holds text");
        let edited: String = doc.text(text).unwrap().chars().rev().collect();
        doc.set_text(text, &edited);
        drop(doc);
        // When
        s.hover(s.row + 52.);
        // Then
        assert_eq!(s.certified_since(drawn), None, "row y={}", s.row);
    }
}

fn first_text(doc: &Document, node: vapors_dom::NodeId) -> Option<vapors_dom::NodeId> {
    if doc.text(node).is_some_and(|t| t.chars().count() > 1) {
        return Some(node);
    }
    doc.children(node)
        .into_iter()
        .find_map(|child| first_text(doc, child))
}

/// `colour` as `to_css` writes a computed opaque or transparent colour.
fn css(colour: vapors_scene::Color) -> String {
    match colour.to_rgba8() {
        [_, _, _, 0] => "transparent".into(),
        [r, g, b, 255] => format!("rgb({r} {g} {b})"),
        other => panic!(
            "a hover row fill of alpha {}: add its CSS form to css()",
            other[3]
        ),
    }
}
