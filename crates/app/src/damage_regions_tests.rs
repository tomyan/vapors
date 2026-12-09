use super::*;

const SIZE: Size = Size {
    width: 100,
    height: 100,
};

fn s(x: u32, y: u32, width: u32, height: u32) -> Scissor {
    Scissor {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn no_rects_draw_no_regions() {
    assert_eq!(of(&[], SIZE), Draw::Regions(Vec::new()));
}

#[test]
fn a_rect_is_grown_out_to_whole_pixels() {
    // When
    let draw = of(&[Rect::new(10.2, 20.7, 30.1, 40.5)], SIZE);

    // Then
    assert_eq!(draw, Draw::Regions(vec![s(10, 20, 21, 21)]));
}

#[test]
fn rects_apart_stay_apart() {
    // When
    let draw = of(
        &[Rect::new(0., 0., 10., 10.), Rect::new(20., 20., 30., 30.)],
        SIZE,
    );

    // Then
    assert_eq!(
        draw,
        Draw::Regions(vec![s(0, 0, 10, 10), s(20, 20, 10, 10)])
    );
}

#[test]
fn overlapping_and_touching_rects_merge_through_a_chain() {
    // Given: the third touches the first, the fourth overlaps the third
    // and the second
    let rects = [
        Rect::new(0., 0., 10., 10.),
        Rect::new(40., 0., 50., 10.),
        Rect::new(10., 0., 20., 10.),
        Rect::new(15., 5., 42., 8.),
    ];

    // When
    let draw = of(&rects, SIZE);

    // Then
    assert_eq!(draw, Draw::Regions(vec![s(0, 0, 50, 10)]));
}

#[test]
fn rects_off_the_target_are_dropped_and_others_cut_to_it() {
    // When
    let draw = of(
        &[
            Rect::new(-50., -50., -10., -10.),
            Rect::new(90., 90., 120., 120.),
        ],
        SIZE,
    );

    // Then
    assert_eq!(draw, Draw::Regions(vec![s(90, 90, 10, 10)]));
}

#[test]
fn regions_over_half_the_target_draw_it_whole() {
    // When
    let draw = of(&[Rect::new(0., 0., 100., 51.)], SIZE);

    // Then
    assert_eq!(draw, Draw::Whole(WholeReason::CutOver));
}

#[test]
fn regions_of_half_the_target_or_less_are_drawn_as_regions() {
    // When
    let draw = of(&[Rect::new(0., 0., 100., 50.)], SIZE);

    // Then
    assert_eq!(draw, Draw::Regions(vec![s(0, 0, 100, 50)]));
}
