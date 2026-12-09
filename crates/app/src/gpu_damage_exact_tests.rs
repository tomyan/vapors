//! Damage frames drawn exactly: an unchanged frame draws no region and
//! counts no work, a hard-edged fill change draws its box and the 1 px
//! fringe only, and a region cleared to an odd translucent canvas colour
//! equals a full draw's clear.

use vapors_dom::Dom;
use vapors_gpu_harness::gpu;

use crate::gpu_damage_tests::{Page, SIZE, body, frames_equal_full_draws, page, take_last};
use crate::gpu_hover_tests::{draw, full_draw};
use crate::{Drew, ElementsApp, WholeReason};

#[test]
fn gpu_an_unchanged_frame_draws_no_region() {
    // When
    let drawn = frames_equal_full_draws(&[("nothing", &|_| {})]);

    // Then
    assert_eq!(drawn[0].1, Drew::Regions(0), "{drawn:#?}");
}

#[test]
fn gpu_an_unchanged_frame_counts_no_work() {
    // Given: an app that has drawn its page
    let gpu = gpu();
    let page = page();
    let mut app = ElementsApp::new(page.doc.clone());
    draw(&mut app, &gpu, SIZE);

    // When: a frame with nothing changed
    draw(&mut app, &gpu, SIZE);

    // Then: no draws and no batches, not the frame before's
    let counts = app.frame_counts();
    let work = (
        counts.total().draw_calls,
        counts.batches_written,
        counts.batches_kept,
    );
    assert_eq!(work, (0, 0, 0), "{counts:#?}");
}

#[test]
fn gpu_a_hard_edged_fill_change_draws_its_box_and_the_one_pixel_fringe_only() {
    // Given: a row with whole-pixel edges, no radius, border or shadow
    let row_box = |p: &Page| {
        let doc = p.doc.borrow();
        let b = doc.painted().unwrap().border_box(p.rows[2]).unwrap();
        (b.x, b.y, b.width, b.height)
    };

    // When: its fill changes, every pixel of it to its outermost row
    // and column
    let gpu = gpu();
    let (page, twin) = (page(), page());
    let mut app = ElementsApp::new(page.doc.clone());
    draw(&mut app, &gpu, SIZE);
    for p in [&page, &twin] {
        p.doc
            .borrow_mut()
            .set_attribute(p.rows[2], "class", "row warm");
    }
    let pixels = draw(&mut app, &gpu, SIZE);

    // Then: one region, the box grown by the scene's 1 px fringe
    // (`vapors_scene` FRINGE), equal to a full draw
    let (x, y, width, height) = row_box(&page);
    assert_eq!(
        (x.fract(), y.fract(), width.fract(), height.fract()),
        (0., 0., 0., 0.)
    );
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // whole, small
    let fringed = vapors_scene::Scissor {
        x: x as u32 - 1,
        y: y as u32 - 1,
        width: width as u32 + 2,
        height: height as u32 + 2,
    };
    assert!(
        pixels == full_draw(&twin.doc, &gpu, SIZE),
        "the damage draw differs from a full draw"
    );
    assert_eq!(app.last_regions(), Some(&[fringed][..]));
}

#[test]
fn gpu_a_region_cleared_to_an_odd_canvas_colour_equals_a_full_draws_clear() {
    // When: the canvas takes a colour whose channels are not 0 or 1, a
    // translucent one, then a row is taken out over it
    let drawn = frames_equal_full_draws(&[
        ("canvas coloured", &|p| {
            let mut doc = p.doc.borrow_mut();
            let html = doc.root();
            doc.set_attribute(html, "style", "background-color: #3a7bd5c9;");
        }),
        ("row taken out", &|p| take_last(p, body)),
    ]);

    // Then: the canvas change draws whole, the removal its region
    let shape: Vec<_> = drawn.iter().map(|d| (d.1, d.2)).collect();
    let canvas = Some(vapors_elements::DamageDecline::CanvasOrScale);
    let whole = Drew::Whole(WholeReason::DamageUnknown);
    assert_eq!(
        shape,
        vec![(whole, canvas), (Drew::Regions(1), None)],
        "{drawn:#?}"
    );
}
