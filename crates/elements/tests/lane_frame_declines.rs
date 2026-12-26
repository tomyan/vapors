//! Lanes whose children cannot be frames (`docs/plans/splice-layout.md`,
//! section 11.1): a start that is not whole device pixels at the scale
//! is counted and the lane keeps the placement from before, a margin
//! a row's child collapses through the row included; a lane whose
//! starts are whole at the scale is framed. A scroll container in
//! a row no longer declines (`lane_scrollers.rs`). Each case matches a
//! full update.

use crate::support;

use support::lane_page::header_list;
use support::narrow_list::ROWS;
use support::viewport;
use vapors_dom::Dom;
use vapors_elements::{LaneDecline, Viewport};

/// The header a whole 10px, so body's lane does not collapse through it.
const HEAD: &str = "body { margin: 0; } .head { height: 10px; }";

/// The view at `scale`.
fn view(scale: f32) -> Viewport {
    Viewport {
        scale,
        ..viewport(400.0, 300.0)
    }
}

#[test]
fn a_list_with_a_fractional_row_is_counted_and_placed_as_before() {
    // Given: one row a fraction of a pixel taller, so later starts are
    // not whole device pixels
    let page = header_list(
        100,
        &format!("{ROWS} {HEAD} .odd {{ height: 20.5px; }}"),
        view(1.0),
    );

    // When
    let counts = page.edited(view(1.0), |page| {
        page.doc
            .borrow_mut()
            .set_attribute(page.rows[10], "class", "row odd");
    });

    // Then: the list is not framed; its later rows move as before
    assert_eq!(
        counts.lane_unframed,
        Some(LaneDecline::LaneFramePixel),
        "{counts:?}"
    );
    assert!(counts.boxes_moved > 0, "{counts:?}");
}

#[test]
fn rows_whole_at_scale_2_are_framed() {
    // Given: rows 20.5px tall, 41 device pixels at scale 2
    let page = header_list(
        100,
        &format!("{ROWS} {HEAD} .row {{ height: 20.5px; }}"),
        view(2.0),
    );

    // When
    let counts = page.edited(view(2.0), |page| _ = page.insert_at(50));

    // Then: framed; the list, body and html grow and no row moves
    assert_eq!(counts.lanes_unframed, 0, "{counts:?}");
    assert!(counts.boxes_moved <= 3, "{counts:?}");
}

#[test]
fn rows_fractional_at_scale_1_5_are_counted_and_placed_as_before() {
    // Given: rows 20.5px tall, 30.75 device pixels at scale 1.5
    let page = header_list(
        100,
        &format!("{ROWS} {HEAD} .row {{ height: 20.5px; }}"),
        view(1.5),
    );

    // When
    let counts = page.edited(view(1.5), |page| _ = page.insert_at(50));

    // Then
    assert_eq!(
        counts.lane_unframed,
        Some(LaneDecline::LaneFramePixel),
        "{counts:?}"
    );
    assert!(counts.boxes_moved > 50, "{counts:?}");
}

/// Block rows 20px tall under a 20px header, whole device pixels at
/// every scale below; `.open`, a row whose height is its content's, so
/// both margins of its cell collapse through it; and `.gap`, a cell
/// 20px tall with 5px margins: whole device pixels at scales 1, 2 and
/// 3, a fraction at 1.25, 1.5, 1.75 and 2.5.
const COLLAPSING: &str = "body { margin: 0; } .head { height: 20px; } \
    .row { height: 20px; } .row.open { height: auto; } \
    .gap { height: 20px; margin: 5px 0; }";

#[test]
fn a_margin_collapsing_through_a_row_frames_the_list_only_where_it_is_whole_device_pixels() {
    for (scale, whole) in [
        (1.0, true),
        (1.25, false),
        (1.5, false),
        (1.75, false),
        (2.0, true),
        (2.5, false),
        (3.0, true),
    ] {
        // Given: a framed list of block rows
        let page = header_list(100, COLLAPSING, view(scale));
        let framed = page.doc.borrow().update_counts();
        let premise = framed.lanes_framed >= 1 && framed.lanes_unframed == 0;
        assert!(premise, "premise, scale {scale}: {framed:?}");

        // When: a row opens and its cell takes the margins, which
        // collapse through the row, so every start after it moves 10px
        let counts = page.edited(view(scale), |page| {
            let mut doc = page.doc.borrow_mut();
            doc.set_attribute(page.rows[10], "class", "row open");
            let cell = doc.children(page.rows[10])[0];
            doc.set_attribute(cell, "class", "cell gap");
        });

        // Then
        let declined = (!whole).then_some(LaneDecline::LaneFramePixel);
        assert_eq!(counts.lane_unframed, declined, "scale {scale}: {counts:?}");
    }
}
