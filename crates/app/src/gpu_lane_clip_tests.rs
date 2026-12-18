//! Rows removed from a framed lane that a clip cuts short of the view
//! (E380): the frame after the update equals a full draw of the same
//! state. The kept batches once left out a row that the removal moved
//! into the clip (`Frames::lane_seen` took the lane's ends from the view
//! alone), which the debug check caught and a release build drew as the
//! list's background.

use vapors_gpu_harness::gpu;

use crate::ElementsApp;
use crate::gpu_damage_lane_band_tests::{AFTER, SIZE, page, remove};
use crate::gpu_hover_tests::{draw, full_draw};

/// A page and how rows are removed from it: `scrolled` puts the list in
/// a 120 px scroll container (a second clip around its own).
struct Case {
    name: &'static str,
    scrolled: bool,
    rows: usize,
    list_css: &'static str,
    removed: &'static [usize],
}

const CLIPPED: &str = ".list { height: 60px; }";

const CASES: &[Case] = &[
    Case {
        name: "adjacent rows in the clip",
        scrolled: false,
        rows: 40,
        list_css: CLIPPED,
        removed: &[3, 4],
    },
    Case {
        name: "adjacent rows below the clip",
        scrolled: false,
        rows: 40,
        list_css: CLIPPED,
        removed: &[30, 31],
    },
    Case {
        name: "rows apart",
        scrolled: false,
        rows: 40,
        list_css: CLIPPED,
        removed: &[3, 7],
    },
    Case {
        name: "the first visible row",
        scrolled: false,
        rows: 40,
        list_css: CLIPPED,
        removed: &[0],
    },
    Case {
        name: "the last visible row",
        scrolled: false,
        rows: 40,
        list_css: CLIPPED,
        removed: &[29],
    },
    Case {
        name: "rows straddling the clip edge",
        scrolled: false,
        rows: 40,
        list_css: ".list { height: 61px; }",
        removed: &[29, 30],
    },
    Case {
        name: "a clip that shows nothing",
        scrolled: false,
        rows: 40,
        list_css: ".list { height: 0; }",
        removed: &[3, 4],
    },
    Case {
        name: "an auto-height list",
        scrolled: false,
        rows: 40,
        list_css: "",
        removed: &[3, 4],
    },
    Case {
        name: "a 300 px list the rows do not overflow",
        scrolled: false,
        rows: 40,
        list_css: ".list { height: 300px; }",
        removed: &[3, 4],
    },
    Case {
        name: "a clip inside a scroll container",
        scrolled: true,
        rows: 40,
        list_css: CLIPPED,
        removed: &[3, 4],
    },
    Case {
        name: "a long list, rows near the top",
        scrolled: false,
        rows: 100,
        list_css: CLIPPED,
        removed: &[10, 11, 12],
    },
];

#[test]
fn gpu_rows_removed_from_a_clipped_lane_draw_as_a_full_draw_does() {
    let gpu = gpu();
    for case in CASES {
        // Given
        let css = (case.list_css, AFTER);
        let (page, twin) = (
            page(case.scrolled, case.rows, css),
            page(case.scrolled, case.rows, css),
        );
        let mut app = ElementsApp::new(page.doc.clone());
        draw(&mut app, &gpu, SIZE);

        // When
        for &at in case.removed {
            remove(at)(&page);
            remove(at)(&twin);
        }
        let after = draw(&mut app, &gpu, SIZE);

        // Then
        let full = full_draw(&twin.doc, &gpu, SIZE);
        let differing = after
            .as_chunks::<4>()
            .0
            .iter()
            .zip(full.as_chunks::<4>().0)
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(
            differing, 0,
            "{}: pixels differing from a full draw",
            case.name
        );
    }
}
