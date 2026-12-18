//! E380: other edits of a clipped framed lane than taking rows out at
//! scale 1: at scale 2, rows put in, a rounded clip, and the clip itself
//! changed in the same update (taller, shorter, narrower, to no width).
//! Each is compared with the scene batched afresh. A clip that changes
//! moves its lane's frames, so the steps are sorted again (1); that is also
//! why the lane's vertical-only ends need no trigger for a clip changed
//! sideways.

use vapors_dom::{Dom, NodeId};

use super::{Case, assert_kept_is_fresh, draw, page};
use crate::document::Document;

const CLIPPED: &str = ".list { height: 60px; overflow: hidden; }";

/// A case, and what it does to the page in one update.
struct Edit {
    case: Case,
    apply: fn(&mut Document, NodeId, &[NodeId]),
}

fn take_out_3_and_4(doc: &mut Document, _: NodeId, rows: &[NodeId]) {
    doc.remove(rows[3]);
    doc.remove(rows[4]);
}

fn put_in_two_before_3(doc: &mut Document, list: NodeId, rows: &[NodeId]) {
    for _ in 0..2 {
        let row = doc.create_element("div");
        doc.set_attribute(row, "class", "row odd");
        doc.insert_before(list, row, Some(rows[3]));
    }
}

fn take_out_and_shorten(doc: &mut Document, list: NodeId, rows: &[NodeId]) {
    take_out_3_and_4(doc, list, rows);
    doc.set_attribute(list, "class", "list short");
}

fn take_out_and_lengthen(doc: &mut Document, list: NodeId, rows: &[NodeId]) {
    take_out_3_and_4(doc, list, rows);
    doc.set_attribute(list, "class", "list tall");
}

fn take_out_and_narrow(doc: &mut Document, list: NodeId, rows: &[NodeId]) {
    take_out_3_and_4(doc, list, rows);
    doc.set_attribute(list, "class", "list narrow");
}

fn take_out_and_close(doc: &mut Document, list: NodeId, rows: &[NodeId]) {
    take_out_3_and_4(doc, list, rows);
    doc.set_attribute(list, "class", "list closed");
}

/// The clip, and the variants that change it.
const CHANGING: &str = ".list { height: 60px; overflow: hidden; } \
    .list.short { height: 40px; } .list.tall { height: 80px; } \
    .list.narrow { width: 100px; } .list.closed { width: 0; }";

fn edit(
    name: &'static str,
    css: &'static str,
    scale: f32,
    apply: EditFn,
    sorted_again: usize,
) -> Edit {
    let case = Case {
        name,
        css,
        scale,
        nested: false,
        removed: &[],
        sorted_again,
    };
    Edit { case, apply }
}

type EditFn = fn(&mut Document, NodeId, &[NodeId]);

fn edits() -> Vec<Edit> {
    vec![
        edit("two rows out at scale 2", CLIPPED, 2.0, take_out_3_and_4, 0),
        edit("two rows put in", CLIPPED, 1.0, put_in_two_before_3, 0),
        edit(
            "rows out of a rounded clip",
            ".list { height: 60px; overflow: hidden; border-radius: 12px; }",
            1.0,
            take_out_3_and_4,
            0,
        ),
        edit(
            "rows out as the clip shortens",
            CHANGING,
            1.0,
            take_out_and_shorten,
            1,
        ),
        edit(
            "rows out as the clip lengthens",
            CHANGING,
            1.0,
            take_out_and_lengthen,
            1,
        ),
        edit(
            "rows out as the clip narrows",
            CHANGING,
            1.0,
            take_out_and_narrow,
            1,
        ),
        edit(
            "rows out as the clip closes to no width",
            CHANGING,
            1.0,
            take_out_and_close,
            1,
        ),
    ]
}

#[test]
fn edits_of_a_clipped_lane_are_batched_as_a_fresh_search_batches_them() {
    for edit in edits() {
        // Given
        let (mut doc, list, rows) = page(&edit.case);

        // When
        (edit.apply)(&mut doc, list, &rows);
        draw(&mut doc, edit.case.scale);

        // Then
        assert_kept_is_fresh(&doc, &edit.case);
        let sorted_again = doc.update_counts().batch_steps_sorted_again;
        assert_eq!(
            sorted_again, edit.case.sorted_again,
            "{}: steps sorted again",
            edit.case.name
        );
    }
}
