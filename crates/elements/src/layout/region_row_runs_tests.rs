//! The row program's kept shapes over several layout runs of one root in
//! one layout, and beside copies: the record that stands is the last
//! layout run's, as a nested tree would write it, and a root that takes
//! an alike root's copy is read from its boxes at its next ask.

use taffy::{AvailableSpace, LayoutInput, Line, RequestedAxis, RunMode, Size, SizingMode};
use vapors_dom::NodeId;

use super::row_tests::{FIX, VIEWPORT, cell, page};
use crate::document::Document;
use crate::layout::Source;
use crate::layout::region::nested::{GuardBuilt, NestedBoxes, NestedCounts};
use crate::layout::region::{Member, RegionRecord};
use crate::layout::region_eval::{RegionEval, RegionShared};

/// A page of one row holding a 200 px cell with its text centred, laid
/// out; the cell.
fn centred() -> (Document, NodeId) {
    let mut doc = page(1, |doc, row, _| {
        cell(doc, row, "centre", "label", &["in the middle"]);
    });
    doc.update(VIEWPORT).expect("updates");
    let row = doc.children(doc.body())[0];
    let root = doc.children(row)[0];
    (doc, root)
}

/// A layout run of a root `width` px wide and 51 px high.
fn run(width: f32) -> LayoutInput {
    let known = Size {
        width: Some(width),
        height: Some(51.0),
    };
    LayoutInput {
        run_mode: RunMode::PerformLayout,
        sizing_mode: SizingMode::InherentSize,
        axis: RequestedAxis::Both,
        known_dimensions: known,
        known_dimensions_are_definite: Size {
            width: true,
            height: true,
        },
        parent_size: known,
        available_space: known.map(|size| AvailableSpace::Definite(size.unwrap_or(0.0))),
        vertical_margins_are_collapsible: Line::FALSE,
    }
}

/// `root`'s members as they stand after `ask` is given an evaluator over
/// `doc` holding its kept shapes (the row program on or off): the record
/// the evaluator wrote last, else the standing one; and its counts.
fn members_after(
    doc: &mut Document,
    root: NodeId,
    programs: bool,
    ask: impl FnOnce(&mut NestedBoxes<'_>, &mut dyn FnMut(&mut NestedBoxes<'_>, f32)),
) -> (Vec<Member>, NestedCounts) {
    let text_marks = doc.focused_text_marks(1.0);
    let kept = doc.kept.as_ref().expect("updated");
    let source = Source {
        arena: &doc.arena,
        used: &kept.used,
        images: &doc.images,
        text_marks,
        regions_on: true,
        guard_built: GuardBuilt::default(),
        rows: None,
    };
    let mut nested = NestedBoxes::new(&source);
    nested.programs = programs;
    nested.rows = std::mem::take(&mut doc.boxes.region_rows);
    let (fonts, texts) = (&mut doc.fonts, &mut doc.texts);
    let mut lay_out = |nested: &mut NestedBoxes<'_>, width: f32| {
        let shared = RegionShared {
            fonts: &mut *fonts,
            cache: &mut *texts,
            scale: 1.0,
            calcs: &kept.calcs,
            lanes_enabled: false,
        };
        nested.lay_out((root, 0), run(width), None, shared);
    };
    ask(&mut nested, &mut lay_out);
    let written = nested.records.get(&root).cloned();
    let standing = || doc.boxes.regions.record(root).cloned();
    let RegionRecord { members, .. } = written.or_else(standing).expect("a record");
    (members, nested.counts)
}

/// The members a nested tree places at `width`.
fn nested_tree_members(width: f32) -> Vec<Member> {
    let (mut doc, root) = centred();
    members_after(&mut doc, root, false, |nested, lay_out| {
        lay_out(nested, width);
    })
    .0
}

#[test]
fn the_record_is_the_last_layout_runs_whatever_the_order_of_the_runs() {
    // Given: each order of a run at the standing record's width and one
    // at another, and the same width twice
    for widths in [
        [200.0, 300.0],
        [300.0, 200.0],
        [300.0, 300.0],
        [200.0, 200.0],
    ] {
        let (mut doc, root) = centred();

        // When
        let (members, counts) = members_after(&mut doc, root, true, |nested, lay_out| {
            for &width in &widths {
                lay_out(nested, width);
            }
        });

        // Then
        assert_eq!(
            members,
            nested_tree_members(widths[1]),
            "runs at {widths:?}: {counts:?}; {FIX}"
        );
        assert_eq!(counts.programs, 2, "runs at {widths:?}: {counts:?}; {FIX}");
    }
}

#[test]
fn a_run_at_the_standing_records_size_builds_no_box_and_a_run_at_another_builds_them() {
    // Given
    let (mut doc, root) = centred();

    // When
    let (_, counts) = members_after(&mut doc, root, true, |nested, lay_out| {
        lay_out(nested, 200.0);
        lay_out(nested, 300.0);
        lay_out(nested, 300.0);
    });

    // Then
    assert_eq!(
        (counts.programs, counts.unbuilt, counts.member_builds),
        (3, 2, 1),
        "{counts:?}; {FIX}"
    );
}

#[test]
fn a_root_that_took_a_copy_is_read_from_its_boxes_at_its_next_ask() {
    // Given
    let (mut doc, root) = centred();

    // When: the root takes another root's answers, then is asked itself
    let (members, counts) = members_after(&mut doc, root, true, |nested, lay_out| {
        nested.copied(root, (root, 0));
        lay_out(nested, 200.0);
    });

    // Then
    assert_eq!(
        (counts.unbuilt, counts.member_builds),
        (0, 1),
        "{counts:?}; {FIX}"
    );
    assert_eq!(members, nested_tree_members(200.0), "{FIX}");
}

#[test]
fn a_copy_of_a_root_answered_from_its_shape_is_owed_from_its_standing_record() {
    // Given
    let (mut doc, root) = centred();
    let standing = doc.boxes.regions.record(root).cloned().expect("a record");

    // When: the root is answered from its shape, which writes no record,
    // and another root takes its answers
    let text_marks = doc.focused_text_marks(1.0);
    let kept = doc.kept.as_ref().expect("updated");
    let source = Source {
        arena: &doc.arena,
        used: &kept.used,
        images: &doc.images,
        text_marks,
        regions_on: true,
        guard_built: GuardBuilt::default(),
        rows: None,
    };
    let mut nested = NestedBoxes::new(&source);
    nested.rows = std::mem::take(&mut doc.boxes.region_rows);
    let shared = RegionShared {
        fonts: &mut doc.fonts,
        cache: &mut doc.texts,
        scale: 1.0,
        calcs: &kept.calcs,
        lanes_enabled: false,
    };
    nested.lay_out((root, 0), run(200.0), None, shared);
    nested.copied(root, (root, 0));
    nested.finish_copies();

    // Then: the copy is made from the standing record, which is the one
    // the shape's answers are for
    assert!(nested.records.is_empty(), "{FIX}");
    assert_eq!(nested.owed.len(), 1, "{FIX}");
    assert_eq!(nested.owed[0].theirs, root, "{FIX}");
    assert_eq!(doc.boxes.regions.record(root), Some(&standing), "{FIX}");
}
