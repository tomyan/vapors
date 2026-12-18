//! Placing directly as Taffy places, for what no CSS property sets yet
//! or what a page cannot update with (a fixed box below an absolute
//! one, entry 374): each set on the boxes' styles before placing.

use taffy::{Contain, Direction, Overflow, Point, Position};

use super::{HOLDER, placed_with, style_of};
use crate::layout::tree::BoxTree;

type Restyle = fn(&mut BoxTree<'_>, [usize; 3]);

/// A restyling, what the case's style is, and whether the case is
/// placed directly.
const RESTYLED: [(&str, &str, Restyle, bool); 7] = [
    (
        "right to left holder",
        "left: 1px; top: 2px;",
        |tree, [holder, _, _]| {
            style_of(tree, holder).direction = Direction::Rtl;
        },
        false,
    ),
    (
        "scroll bars of a width",
        "left: 1px; top: 2px; overflow: scroll;",
        |tree, [_, case, _]| {
            style_of(tree, case).scrollbar_width = 15.0;
        },
        true,
    ),
    (
        "scrolling across only",
        "left: 1px; top: 2px; height: 10px;",
        |tree, [_, case, _]| {
            let style = style_of(tree, case);
            (style.overflow, style.scrollbar_width) = (
                Point {
                    x: Overflow::Scroll,
                    y: Overflow::Visible,
                },
                7.0,
            );
        },
        true,
    ),
    (
        "clipped down only",
        "left: 1px; top: 2px; height: 10px;",
        |tree, [_, case, _]| {
            style_of(tree, case).overflow = Point {
                x: Overflow::Visible,
                y: Overflow::Clip,
            };
        },
        true,
    ),
    (
        "containment",
        "left: 1px; top: 2px;",
        |tree, [_, case, _]| {
            style_of(tree, case).contain = Contain::PAINT;
        },
        true,
    ),
    (
        "a scrolling holder, a box out of reach",
        "left: -300px; top: -200px; width: 10px; height: 10px; overflow: hidden;",
        |tree, [holder, _, _]| {
            style_of(tree, holder).overflow = Point {
                x: Overflow::Scroll,
                y: Overflow::Scroll,
            };
        },
        true,
    ),
    (
        "a fixed box below the case",
        "left: 1px; top: 2px;",
        |tree, [_, _, inner]| {
            style_of(tree, inner).position = Position::Fixed;
        },
        true,
    ),
];

#[test]
fn a_restyled_box_placed_directly_is_placed_as_taffy_places_it() {
    for (name, style, restyle, direct) in RESTYLED {
        // Given
        let css = format!("{HOLDER}.case {{ position: absolute; {style} }}");

        // When
        let directly = placed_with(&css, true, restyle);
        let by_taffy = placed_with(&css, false, restyle);

        // Then
        assert_eq!(directly.direct, direct, "{name}");
        assert_eq!(directly.placing, by_taffy.placing, "{name}");
    }
}

#[test]
fn a_holder_that_claims_nothing_passes_every_box_on_as_taffy_does() {
    // Given: a holder not positioned, so not its boxes' containing block
    let css = format!("{HOLDER}.case {{ position: absolute; left: 1px; top: 2px; }}");
    let unpositioned: Restyle = |tree, [holder, _, _]| {
        style_of(tree, holder).position = Position::Static;
    };

    // When
    let directly = placed_with(&css, true, unpositioned);

    // Then
    assert!(directly.direct);
    assert_eq!(directly.placing.hoisted, Vec::<usize>::new());
    assert_eq!(
        directly.placing,
        placed_with(&css, false, unpositioned).placing
    );
}
