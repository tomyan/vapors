//! The bench's show, on its order row template (compiler-examples'
//! copy, held to the bench's by vapors-compiler's `region_select_bench`
//! tests) with its numbers and amounts, which never repeat. The bench's
//! `Work` reads only `UpdateCounts`, so its pins (gui-bench-app's
//! `filter_work_tests.rs` SHOW, `search_vacate.rs`) cannot fail on member
//! work; this holds the member counts on that template: built by the
//! guard, recorded and sized once a member, none built at an ask, and
//! each sum equal to regions off. It is not the bench page: the keyed
//! list, the dashboard around it and its 20 and 40 rows are not here.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_compiler_examples::region_order_row::{RegionOrderRow, RegionOrderRowProps};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::region::build::production_selection;
use crate::layout::region::parity::assert_as_off;
use crate::update::Viewport;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "member work on the bench's show moved or grew: layout/region_nested_keep.rs, \
    region_nested_row.rs, repaint.rs; reproduce: cargo nextest run -p vapors-elements layout::region::bench_show";

/// The bench's viewport (docs/gui-bench/spec/dashboard.rs): the amount
/// cell, at 848 px and 120 wide, is in view as on the bench.
const BENCH: Viewport = Viewport {
    width: 1280.0,
    height: 800.0,
    scale: 1.0,
};
const ORDERS: usize = 48;
/// A span and its text in each of the number and amount cells, the
/// pill and its text in the status cell, and the avatar (a centred text
/// item), the name and their two texts in the customer cell: all in the
/// row program's shape (`region_row_form.rs`), so each cell is a region.
const MEMBERS_A_ROW: usize = 10;
/// The number, customer, status and amount cells.
const ROOTS_A_ROW: usize = 4;
/// The status and customer cells, whose strings every row shares.
const COPIED_ROOTS: usize = 2;
/// The pill and its text, and the customer cell's four.
const COPIED_MEMBERS: usize = 6;

/// Whether order `index` is refunded: every fourth from 1, as on the
/// bench (dashboard.rs order).
fn refunded(index: usize) -> bool {
    index % 4 == 1
}

type Doc = Rc<RefCell<Document>>;

/// The page and its mounted rows by order.
struct Page {
    doc: Doc,
    rows: Vec<(usize, RegionOrderRow)>,
}

impl Page {
    /// The orders not refunded, mounted and updated.
    fn kept(regions_off: bool) -> Self {
        let doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
        doc.borrow_mut().boxes.regions_off = regions_off;
        let body = doc.borrow().body();
        let rows = (0..ORDERS).filter(|&index| !refunded(index));
        let rows = rows
            .map(|index| {
                (
                    index,
                    RegionOrderRow::mount(&doc, body, RegionOrderRowProps { index }),
                )
            })
            .collect();
        let page = Self { doc, rows };
        page.update();
        page
    }

    fn update(&self) {
        self.doc.borrow_mut().update(BENCH).expect("updates");
    }

    /// The refunded orders mounted each before the order after it, and
    /// the page updated.
    fn show(&mut self) {
        let body = self.doc.borrow().body();
        for index in (0..ORDERS).filter(|&index| refunded(index)) {
            let at = self.rows.partition_point(|(other, _)| *other < index);
            let before = self.rows.get(at).map(|(_, row)| row.roots()[0]);
            let row = RegionOrderRow::mount_before(
                &self.doc,
                body,
                before,
                RegionOrderRowProps { index },
            );
            self.rows.insert(at, (index, row));
        }
        self.update();
    }

    /// The refunded orders unmounted, and the page updated.
    fn hide(&mut self) {
        let (hidden, kept) = std::mem::take(&mut self.rows)
            .into_iter()
            .partition(|(index, _)| refunded(*index));
        self.rows = kept;
        for (_, row) in hidden {
            row.unmount(&self.doc);
        }
        self.update();
    }

    /// The text of each element of `class`, in document order.
    fn texts(&self, class: &str) -> Vec<String> {
        let doc = self.doc.borrow();
        let mut texts = Vec::new();
        let mut stack = vec![doc.body()];
        while let Some(node) = stack.pop() {
            if doc.attribute(node, "class") == Some(class) {
                let text = doc.children(node)[0];
                texts.push(doc.text(text).expect("a text").to_string());
            }
            stack.extend(doc.children(node).into_iter().rev());
        }
        texts
    }
}

/// The kept page with regions off and on.
fn pages() -> [Page; 2] {
    [true, false].map(Page::kept)
}

/// Panics unless `texts` holds `count` strings, no two equal.
fn assert_distinct(texts: &[String], count: usize) {
    let unique: std::collections::BTreeSet<&String> = texts.iter().collect();
    assert_eq!(
        (texts.len(), unique.len()),
        (count, count),
        "the rows' strings repeat: {texts:?}; {FIX}"
    );
}

/// Panics, naming the count, unless the show's member work on `on` is
/// once a member of the `shown` rows and each main-tree sum is `off`'s.
fn assert_show_work(off: &Document, on: &Document, shown: usize) {
    assert_as_off(off, on, FIX);
    let counts = on.boxes.region_counts;
    // This template gives every row one status label and one customer,
    // so of the shown rows' status and customer cells the first of each
    // is built and each after it copies its record.
    let copied = (shown - 1) * COPIED_ROOTS;
    let roots = shown * ROOTS_A_ROW - copied;
    let members = shown * MEMBERS_A_ROW - (shown - 1) * COPIED_MEMBERS;
    assert_eq!(
        (
            counts.member_builds,
            counts.boxes_visited,
            counts.repeats,
            counts.copies
        ),
        (0, 0, copied, copied),
        "member work: built at an ask or repeated: {counts:?}; {FIX}"
    );
    // Items sized: the built customer cell's two, each other root's one.
    assert_eq!(
        (
            counts.guard_member_boxes,
            counts.row_members_recorded,
            counts.row_items_sized,
            counts.guard_builds_used,
            counts.kept_dropped_unasked
        ),
        (members, members, roots + 1, roots, 0),
        "member work: {counts:?}; {FIX}"
    );
    assert_eq!(
        counts.evaluations,
        EVALUATIONS_A_ROW * shown - COPIED_ASKS * copied,
        "member work: {counts:?}; {FIX}"
    );
    assert_sums(off, on, (shown - 1) * COPIED_MEMBERS);
}

/// Panics unless each main-tree count of `on` plus its member count is
/// `off`'s, `copied` members having been neither built nor placed:
/// their roots copied an earlier record.
fn assert_sums(off: &Document, on: &Document, copied: usize) {
    let (raw_off, raw_on, counts) = (
        off.update_counts(),
        on.update_counts(),
        on.boxes.region_counts,
    );
    let drawn = on.painted().expect("painted").members_drawn;
    assert_eq!(
        [
            raw_on.boxes_built + counts.guard_member_boxes + copied,
            raw_on.boxes_placed + counts.row_members_recorded + copied,
            raw_on.boxes_painted + drawn,
        ],
        [
            raw_off.boxes_built,
            raw_off.boxes_placed,
            raw_off.boxes_painted
        ],
        "member work: built, placed, painted: on {raw_on:?}; off {raw_off:?}; {counts:?}; {FIX}"
    );
    assert_eq!(
        raw_on.scene_items_built, raw_off.scene_items_built,
        "member work: scene items; {FIX}"
    );
}

/// The asks a shown row's four roots take: the number's, the customer's
/// and the status's cells twice each, the amount's once
/// (`region_keep_tests.rs`).
const EVALUATIONS_A_ROW: usize = 7;
/// The asks a status or customer cell that copies a record does not take.
const COPIED_ASKS: usize = 2;

#[test]
fn the_benchs_show_does_each_members_work_once_and_the_main_tree_loses_only_that() {
    // Given: the orders not refunded, laid out; no number or amount
    // repeats among all the orders
    let _production = production_selection();
    let [mut off, mut on] = pages();

    // When: the refunded ones are shown
    off.show();
    on.show();

    // Then
    assert_distinct(&on.texts("order-number"), ORDERS);
    assert_distinct(&on.texts("order-amount"), ORDERS);
    assert_show_work(&off.doc.borrow(), &on.doc.borrow(), ORDERS / 4);
}

#[test]
#[should_panic(expected = "built at an ask or repeated")]
fn the_show_guard_fails_when_a_repeat_with_no_copy_builds_its_members() {
    // Given: texts left out of the repeat key, so the shown rows' cells
    // repeat a kept row's though their strings differ, and record reuse,
    // which needs equal strings, gives them no copy
    let _production = production_selection();
    let _omitted = super::repeat::omitting(super::repeat::Input::Text);
    let [mut off, mut on] = pages();

    // When
    off.show();
    on.show();

    // Then
    assert_show_work(&off.doc.borrow(), &on.doc.borrow(), ORDERS / 4);
}

#[test]
fn an_update_with_no_change_after_the_show_does_no_work() {
    // Given: every order shown
    let _production = production_selection();
    let [_, mut on] = pages();
    on.show();

    // When / Then: nothing is owed, so debug builds hold the update to
    // doing nothing (`update_quiet.rs` `check` panics otherwise)
    assert!(
        on.doc.borrow().quiet(BENCH).is_some(),
        "the update does not start quiet, so the check holds nothing: a change is noted, the viewport \
         differs or work is owed (update_quiet.rs quiet); {FIX}"
    );
    on.update();
}

#[test]
fn rows_hidden_after_the_show_forget_each_member_once() {
    // Given: every order shown
    let _production = production_selection();
    let [mut off, mut on] = pages();
    off.show();
    on.show();

    // When: the refunded ones are hidden again
    off.hide();
    on.hide();

    // Then: each hidden root's members are forgotten once, the sum is
    // regions off's vacated, and only the kept rows' roots remain
    let (off, on) = (off.doc.borrow(), on.doc.borrow());
    assert_as_off(&off, &on, FIX);
    let (raw_off, raw_on, counts) = (
        off.update_counts(),
        on.update_counts(),
        on.boxes.region_counts,
    );
    let hidden = ORDERS / 4;
    assert_eq!(
        counts.members_forgotten,
        hidden * MEMBERS_A_ROW,
        "{counts:?}; {FIX}"
    );
    assert_eq!(
        raw_on.boxes_vacated + counts.members_forgotten,
        raw_off.boxes_vacated,
        "on {raw_on:?}; off {raw_off:?}; {FIX}"
    );
    // Every status cell holds one label and every customer cell one
    // customer: the first row's of each is built and holds a row's
    // shape, each other copied its record and holds none.
    let kept = ORDERS - hidden;
    let held = (
        on.boxes.regions.records().count(),
        on.boxes.region_rows.len(),
    );
    let built = ROOTS_A_ROW - COPIED_ROOTS;
    assert_eq!(
        held,
        (ROOTS_A_ROW * kept, built * kept + COPIED_ROOTS),
        "{FIX}"
    );
}
