use super::meets_pixel;
use crate::layout::BoxRect;

/// A 100 x 60 rect at the origin; with 20px corners their curves are
/// centred at (20, 20), (80, 20), (80, 40) and (20, 40).
const RECT: BoxRect = BoxRect {
    x: 0.0,
    y: 0.0,
    width: 100.0,
    height: 60.0,
};

#[test]
fn a_hit_square_leans_toward_the_box_at_every_curve_but_the_bottom_right() {
    // Given: a point just outside each curve, and the square's corner
    // nearest that curve's centre
    let cases = [
        // top-left: the square's (x+1, y+1) reaches in
        ([5.0, 5.0], true, "21.2px out, the square's (6, 6) 19.8px"),
        ([4.0, 4.0], false, "22.6px out, the square's (5, 5) 21.2px"),
        // top-right: (x, y+1)
        ([94.0, 5.0], true, "20.5px out, the square's (94, 6) 19.8px"),
        ([95.0, 4.0], false, "the square's (95, 5) 21.2px"),
        // bottom-left: (x+1, y)
        ([5.0, 54.0], true, "20.5px out, the square's (6, 54) 19.8px"),
        ([4.0, 55.0], false, "the square's (5, 55) 21.2px"),
        // bottom-right: the point itself, so no lean
        ([94.0, 54.0], true, "19.8px, inside"),
        (
            [94.4, 54.4],
            false,
            "20.4px out, the square's nearest is the point",
        ),
    ];
    for (point, meets, why) in cases {
        // When
        let met = meets_pixel(RECT, [20.0; 4], point);

        // Then
        assert_eq!(met, meets, "{point:?}: {why}");
    }
}

#[test]
fn a_hit_square_meets_a_rect_only_where_it_overlaps_it() {
    // Given: squares at and past the edges (half-open, as the point's rect
    // test), with square and rounded corners
    let cases = [
        ([100.0, 30.0], [20.0; 4], false, "starts on the right edge"),
        ([-1.0, 30.0], [20.0; 4], false, "ends on the left edge"),
        (
            [-0.5, 30.0],
            [20.0; 4],
            true,
            "half over the straight left edge",
        ),
        (
            [50.0, -0.5],
            [20.0; 4],
            true,
            "half over the straight top edge",
        ),
        ([-0.5, -0.5], [0.0; 4], true, "over a square corner"),
        (
            [-1.0, -1.0],
            [0.0; 4],
            false,
            "touching a square corner's point",
        ),
    ];
    for (point, radii, meets, why) in cases {
        // When
        let met = meets_pixel(RECT, radii, point);

        // Then
        assert_eq!(met, meets, "{point:?} with radii {radii:?}: {why}");
    }
}

#[test]
fn radii_past_the_rect_are_fitted_to_it_before_the_square_is_tested() {
    // Given: 30px corners on a 40px tall box, which fit as 20px ones
    // (curves centred at (20, 20)); unfitted the curve would be centred at
    // (30, 30)
    let box_40 = BoxRect {
        height: 40.0,
        ..RECT
    };

    // When: (5, 7)'s square reaches (6, 8): 18.4px from (20, 20), inside the
    // fitted curve; 32.6px from (30, 30), outside the unfitted one
    let met = meets_pixel(box_40, [30.0; 4], [5.0, 7.0]);

    // Then
    assert!(met, "the fitted curve, not the radii as given");
}

#[test]
#[should_panic(expected = "a radius is negative")]
fn a_negative_radius_is_refused() {
    // When / Then
    meets_pixel(RECT, [20.0, -1.0, 20.0, 20.0], [50.0, 30.0]);
}

#[test]
#[should_panic(expected = "the point, rect and radii must be finite")]
fn a_point_that_is_not_a_number_is_refused() {
    // When / Then: a NaN point, which max and min would pass as the rect
    meets_pixel(RECT, [20.0; 4], [f32::NAN, 20.0]);
}

#[test]
fn radii_fitted_to_exactly_their_side_are_taken() {
    // Given: a pill, each side's two radii its whole height
    let radii = [30.0; 4];
    let pill = BoxRect {
        height: 60.0,
        ..RECT
    };

    // When / Then: inside the left end's curve, and in its cut-off corner
    assert!(
        meets_pixel(pill, radii, [10.0, 30.0]),
        "inside the left end"
    );
    assert!(!meets_pixel(pill, radii, [1.0, 1.0]), "outside its curve");
}

#[test]
fn radii_fitted_to_the_same_box_far_down_the_page_are_taken() {
    // Given: a 19.2px tall pill fitted where its rect is at y 80,000, where
    // (y + h) - y rounds to 19.203125, so its radii sum past 19.2
    let far = vapors_scene::Rect::new(0.0, 80_000.0, 100.0, 80_019.2);
    let radii = crate::corners::fitted([9999.0; 4], far);
    let near = BoxRect {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 19.2,
    };
    assert!(
        radii[0] + radii[3] > near.height,
        "the sum is past the side"
    );

    // When / Then: the same box tested near the top: fitted again, not
    // refused, and hit inside its left end
    assert!(meets_pixel(near, radii, [9.0, 9.0]), "inside the left end");
}
