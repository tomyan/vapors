//! The states a patch of many steps refuses (`frame_extents_touched.rs`):
//! an entry and the record of where it is that do not match.

use super::Extents;
use super::tests::{drawn, extents, part, row};
use super::touched_tests::{MANY, frame_of, page, patched, repaint, ten_px};
use crate::blocks::Pos;
use crate::paint_order::Step;

/// `index` patched for every row as the painted page now paints, row 7's
/// step and its label as `named` gives them.
fn patched_with_row_7(index: &mut Extents, named: impl Fn((u64, Step)) -> (u64, Step)) {
    let boxes = page(true);
    let (steps, drawn) = drawn(&boxes);
    let mut labelled: Vec<(u64, Step)> = (1..=MANY).flat_map(|n| drawn.labels_of(n)).collect();
    for labelled in &mut labelled {
        if labelled.1 == Step::Box(7) {
            *labelled = named(*labelled);
        }
    }
    index.patch(&labelled, (&drawn, steps.len()), &boxes);
}

#[test]
#[should_panic(
    expected = "entry for Box(7) is not under the label its step is patched under: a \
                           label was changed without its entry's, or the step has two entries"
)]
fn a_step_patched_under_another_label_than_its_entrys_is_refused() {
    // Given: every row's entry under its label
    let mut index = extents(&page(true));

    // When: row 7 is named under a label no entry was moved to
    patched_with_row_7(&mut index, |(label, step)| (label + 1_000_000, step));
}

#[test]
#[should_panic(expected = "holds an entry for Box(7) that no record tells of")]
fn an_entry_of_a_patched_step_with_no_record_is_refused() {
    // Given: row 7's record lost, its entry still in its frame
    let mut index = extents(&page(true));
    *index.at_mut(Step::Box(7)) = None;

    // When
    patched_with_row_7(&mut index, |named| named);
}

#[test]
#[should_panic(expected = "holds an entry for Box(3) that no record tells of")]
fn an_entry_with_no_record_beside_a_patched_steps_is_refused() {
    // Given: rows 3, 4 and 5 in one frame, and row 3's record lost
    let trio = |n: usize| part(frame_of(n / 3), &[row(ten_px(n))]);
    let mut boxes = page(false);
    repaint(&mut boxes, trio);
    let mut index = extents(&boxes);
    *index.at_mut(Step::Box(3)) = None;

    // When: every row but the third ones is patched
    patched(&mut index, &boxes, (1..=MANY).filter(|n| n % 3 != 0));
}

#[test]
#[should_panic(expected = "holds an entry for Box(7) that no record tells of")]
fn a_second_entry_of_a_patched_step_is_refused() {
    // Given: row 7's entry twice in its frame
    let mut index = extents(&page(true));
    let held = index.frames.get_mut(&frame_of(7)).expect("row 7's frame");
    let entry = *held.entries.iter().next().expect("row 7's entry");
    held.tall.push(entry);

    // When
    patched_with_row_7(&mut index, |named| named);
}

#[test]
#[should_panic(
    expected = "records an entry for Box(7) that no touched frame holds: the entry was \
                           taken out and its record left, the record names another frame than the \
                           entry's, or no entry was made"
)]
fn a_record_of_a_patched_step_with_no_entry_is_refused() {
    // Given: row 7 not painted, so with no entry, and a record of one
    let mut boxes = page(true);
    boxes[7] = None;
    let mut index = extents(&boxes);
    *index.at_mut(Step::Box(7)) = Some((frame_of(7), 0.0, false));

    // When
    patched_with_row_7(&mut index, |named| named);
}

#[test]
#[should_panic(
    expected = "records an entry for Box(7) that no touched frame holds: the entry was \
                           taken out and its record left, the record names another frame than the \
                           entry's, or no entry was made"
)]
fn a_record_naming_another_frame_than_its_entrys_is_refused() {
    // Given: row 7's entry in its frame, its record naming a frame there is not
    let mut index = extents(&page(true));
    *index.at_mut(Step::Box(7)) = Some((frame_of(MANY + 1), 0.0, false));

    // When: row 7 moves to another row's frame, so its old one is not touched
    let mut boxes = page(true);
    boxes[7] = part(frame_of(8), &[row(0.0)]);
    patched(&mut index, &boxes, 1..=MANY);
}

#[test]
#[should_panic(
    expected = "entry for Box(7) is not under the label its step is patched under: a \
                           label was changed without its entry's, or the step has two entries"
)]
fn an_old_entry_left_beside_a_patched_steps_own_is_refused() {
    // Given: before row 7's entry in its frame, one under an older label
    let mut index = extents(&page(true));
    let held = index.frames.get_mut(&frame_of(7)).expect("row 7's frame");
    let mut old = *held.entries.iter().next().expect("row 7's entry");
    old.label -= 1;
    held.entries.insert(Pos::default(), old);

    // When: row 7 is patched under the label its own entry has
    patched_with_row_7(&mut index, |named| named);
}
