use super::Extents;
use super::tests::{drawn, extents, part, quad, row};
use crate::frames::PAGE;
use crate::kept_box::KeptBox;
use crate::paint_order::Step;
use vapors_scene::{Item, Rect, SurfaceId};

/// Rows this many: more steps than `REBUILD` (64) patches one by one.
const MANY: usize = 100;
/// The page's rows besides slot 0's: twice `MANY`.
const PAGE_ROWS: usize = 2 * MANY;

/// Row `n`'s item at `top`: every tenth a surface (it spans every view),
/// every tenth from the fifth taller than `TALL` (kept apart), else a row.
fn item(n: usize, top: f32) -> Item {
    match n % 10 {
        0 => Item::Surface {
            surface: SurfaceId(0),
            rect: Rect::new(0.0, top, 10.0, top + 10.0),
        },
        5 => quad(top, top + 2000.0),
        _ => row(top),
    }
}

/// `index` equal to a fresh one for `boxes`, holding as many blocks, its
/// patch having made it afresh `rebuilds` times and `frames` frames again.
fn assert_fresh(
    index: &mut Extents,
    boxes: &[Option<KeptBox>],
    (rebuilds, frames): (usize, usize),
) {
    let mut fresh = extents(boxes);
    assert_eq!(*index, fresh);
    let (counts, made) = (index.take_counts(), fresh.take_counts());
    assert_eq!(counts.blocks, made.blocks, "blocks held");
    assert_eq!(
        (counts.rebuilds, counts.frames_rebuilt),
        (rebuilds, frames),
        "{counts:?}"
    );
}

/// Row `n`'s top, 10 px a row.
fn ten_px(n: usize) -> f32 {
    f32::from(u16::try_from(n).expect("a test page's row")) * 10.0
}

/// Slots 1 to `MANY` of `boxes` painted as `now` gives each.
fn repaint(boxes: &mut [Option<KeptBox>], now: impl Fn(usize) -> Option<KeptBox>) {
    for (n, slot) in boxes.iter_mut().enumerate().take(MANY + 1).skip(1) {
        *slot = now(n);
    }
}

/// A frame for row `n` of its own, as a framed lane gives each row.
fn frame_of(n: usize) -> usize {
    1000 + n
}

/// `extents` patched for every slot of `slots`, as `boxes` now paint.
fn patched(extents: &mut Extents, boxes: &[Option<KeptBox>], slots: impl Iterator<Item = usize>) {
    let (steps, drawn) = drawn(boxes);
    let labelled: Vec<(u64, Step)> = slots.flat_map(|slot| drawn.labels_of(slot)).collect();
    extents.patch(&labelled, (&drawn, steps.len()), boxes);
}

/// Rows on the page in slot 0 and in the `PAGE_ROWS` slots after `MANY`,
/// so the rows' own frames hold under half the entries; slots 1 to `MANY`
/// each painting a row in its own frame when `painted`.
fn page(painted: bool) -> Vec<Option<KeptBox>> {
    let mut boxes = vec![part(PAGE, &[row(0.0)])];
    boxes.extend((1..=MANY).map(|n| {
        painted
            .then(|| part(frame_of(n), &[item(n, 0.0)]))
            .flatten()
    }));
    boxes.extend((1..=PAGE_ROWS).map(|n| part(PAGE, &[row(ten_px(n))])));
    boxes
}

#[test]
fn rows_put_in_their_own_frames_remake_only_those_frames() {
    // Given: the page's row, and no other row painted yet
    let mut boxes = page(false);
    let mut index = extents(&boxes);

    // When: every row painted in its own frame, more than REBUILD at once
    boxes = page(true);
    patched(&mut index, &boxes, 1..=MANY);

    // Then: the index a fresh one would be, made without remaking the page's frame
    assert_fresh(&mut index, &boxes, (0, MANY));
}

#[test]
fn rows_taken_out_of_their_own_frames_drop_those_frames() {
    // Given
    let mut boxes = page(true);
    let mut index = extents(&boxes);

    // When: every row freed at once
    boxes = page(false);
    patched(&mut index, &boxes, 1..=MANY);

    // Then
    assert_fresh(&mut index, &boxes, (0, MANY));
}

#[test]
fn rows_moved_from_frame_to_frame_remake_both() {
    // Given: each row in its own frame, at 0
    let mut boxes = page(true);
    let mut index = extents(&boxes);

    // When: each row painted again 20 px lower in another frame of its own
    repaint(&mut boxes, |n| part(frame_of(n) + MANY, &[item(n, 20.0)]));
    patched(&mut index, &boxes, 1..=MANY);

    // Then
    assert_fresh(&mut index, &boxes, (0, 2 * MANY));
}

#[test]
fn rows_patched_in_the_frame_that_holds_most_entries_make_the_index_afresh() {
    // Given: every row in the page's frame
    let mut boxes: Vec<Option<KeptBox>> =
        (0..=MANY).map(|n| part(PAGE, &[row(ten_px(n))])).collect();
    let mut index = extents(&boxes);

    // When: every row but the first painted again 5 px lower
    repaint(&mut boxes, |n| part(PAGE, &[row(ten_px(n) + 5.0)]));
    patched(&mut index, &boxes, 1..=MANY);

    // Then: the touched frame is the whole index, so it is made afresh
    assert_fresh(&mut index, &boxes, (1, 0));
}

#[test]
fn tall_steps_sharing_a_frame_keep_their_label_order() {
    // Given: pairs of slots each painting a step taller than TALL in a frame of their own
    let pair = |n: usize, top: f32| part(frame_of(n / 2), &[quad(top, top + 2000.0)]);
    let mut boxes = page(false);
    repaint(&mut boxes, |n| pair(n, 0.0));
    let mut index = extents(&boxes);

    // When: every pair painted again 20 px lower
    repaint(&mut boxes, |n| pair(n, 20.0));
    patched(&mut index, &boxes, 1..=MANY);

    // Then: the pairs' frames made again (slots 1 to 100 make 51 frames)
    assert_fresh(&mut index, &boxes, (0, MANY / 2 + 1));
}

#[test]
fn rows_patched_beside_unpatched_rows_in_their_frames_keep_those_rows() {
    // Given: three slots a frame, each painting a row
    let trio = |n: usize, top: f32| part(frame_of(n / 3), &[row(top)]);
    let mut boxes = page(false);
    repaint(&mut boxes, |n| trio(n, ten_px(n)));
    let mut index = extents(&boxes);

    // When: two rows of each three painted 5 px lower; every third kept
    let changed = (1..=MANY).filter(|n| n % 3 != 0);
    repaint(&mut boxes, |n| {
        trio(n, ten_px(n) + if n % 3 == 0 { 0.0 } else { 5.0 })
    });
    patched(&mut index, &boxes, changed);

    // Then: their 34 frames made again, holding the kept rows too
    assert_fresh(&mut index, &boxes, (0, MANY / 3 + 1));
}

#[test]
fn a_slot_patched_twice_is_made_once() {
    // Given
    let mut boxes = page(false);
    let mut index = extents(&boxes);

    // When: every row painted, the first ten slots named twice, as a scroll
    // container is when painted again and for its thumbs
    boxes = page(true);
    patched(&mut index, &boxes, (1..=MANY).chain(1..=10));

    // Then
    assert_fresh(&mut index, &boxes, (0, MANY));
}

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
    // Given: row 7's entry under its old label, and after it one under its new
    let mut index = extents(&page(true));
    let held = index.frames.get_mut(&frame_of(7)).expect("row 7's frame");
    let mut entry = *held.entries.iter().next().expect("row 7's entry");
    entry.label += 1_000_000;
    held.tall.push(entry);

    // When: row 7 is patched under the new label
    patched_with_row_7(&mut index, |(label, step)| (label + 1_000_000, step));
}
