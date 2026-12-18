use super::*;
use vapors_scene::Color;

const OPAQUE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};

const UNFRAMED: FrameDraw = FrameDraw {
    shift: [0.0, 0.0],
    clip: None,
    rounded: None,
};

fn scissor(x: u32, y: u32, width: u32, height: u32) -> Scissor {
    Scissor {
        x,
        y,
        width,
        height,
    }
}

fn region() -> Rect {
    Rect::new(10.0, 10.0, 110.0, 60.0)
}

#[test]
fn an_opaque_square_quad_over_the_region_covers_all_of_it() {
    // Given
    let quad = Quad::fill(Rect::new(0.0, 0.0, 200.0, 200.0), OPAQUE);

    // When
    let part = opaque_part(&quad, None, &UNFRAMED, region());

    // Then
    assert_eq!(part, Some(scissor(10, 10, 100, 50)));
}

#[test]
fn a_quad_whose_background_is_not_opaque_covers_nothing() {
    // Given: an alpha just under 1
    let quad = Quad::fill(
        Rect::new(0.0, 0.0, 200.0, 200.0),
        Color { a: 0.999, ..OPAQUE },
    );

    // When / Then
    assert_eq!(opaque_part(&quad, None, &UNFRAMED, region()), None);
}

#[test]
fn a_fractional_edge_leaves_its_partly_covered_pixel_out() {
    // Given: the quad's left edge at 20.5 and bottom at 40.25
    let quad = Quad::fill(Rect::new(20.5, 0.0, 200.0, 40.25), OPAQUE);

    // When
    let part = opaque_part(&quad, None, &UNFRAMED, region());

    // Then: only whole pixels at least the edge margin (1 px) inside it
    assert_eq!(part, Some(scissor(22, 10, 88, 29)));
}

#[test]
fn rounded_corners_are_kept_clear_of_on_the_side_that_leaves_more() {
    // Given: radius 12, the region wide and the quad's top edge inside it
    let mut quad = Quad::fill(Rect::new(0.0, 20.0, 200.0, 300.0), OPAQUE);
    quad.radii = [12.0, 0.0, 0.0, 0.0];

    // When
    let part = opaque_part(&quad, None, &UNFRAMED, region());

    // Then: the corner is far left of the region, so the inset is left and
    // right, with the edge margin inside the top edge
    assert_eq!(part, Some(scissor(13, 21, 97, 39)));
}

#[test]
fn a_border_is_left_out_of_the_covered_part() {
    // Given: a 2 px border on the left and top
    let mut quad = Quad::fill(Rect::new(10.0, 10.0, 200.0, 200.0), OPAQUE);
    quad.border = [2.0, 0.0, 0.0, 2.0];
    quad.border_colors = [OPAQUE; 4];

    // When
    let part = opaque_part(&quad, None, &UNFRAMED, region());

    // Then
    assert_eq!(part, Some(scissor(13, 13, 97, 47)));
}

#[test]
fn the_items_clip_and_the_frames_clips_cut_the_covered_part() {
    // Given: an item clip ending at x 80 and a frame clip from y 30
    let quad = Quad::fill(Rect::new(0.0, 0.0, 200.0, 200.0), OPAQUE);
    let item = Clip::square(Rect::new(0.0, 0.0, 80.0, 200.0));
    let frame = FrameDraw {
        clip: Some(Rect::new(0.0, 30.0, 200.0, 200.0)),
        ..UNFRAMED
    };

    // When
    let part = opaque_part(&quad, Some(item), &frame, region());

    // Then
    assert_eq!(part, Some(scissor(10, 30, 70, 30)));
}

#[test]
fn a_rounded_frame_clip_is_kept_clear_of_its_corners() {
    // Given: the frame's rounded clip with radius 8 starting at x 40
    let quad = Quad::fill(Rect::new(0.0, 0.0, 200.0, 200.0), OPAQUE);
    let frame = FrameDraw {
        rounded: Some(Clip::rounded(Rect::new(40.0, 0.0, 300.0, 300.0), [8.0; 4])),
        ..UNFRAMED
    };

    // When
    let part = opaque_part(&quad, None, &frame, region());

    // Then: its corners lie above the region, so it is cut top and bottom only
    assert_eq!(part, Some(scissor(40, 10, 70, 50)));
}

#[test]
fn the_frames_shift_moves_the_quad_and_its_clip() {
    // Given: a quad and its clip in a frame scrolled up by 100
    let quad = Quad::fill(Rect::new(0.0, 100.0, 200.0, 140.0), OPAQUE);
    let item = Clip::square(Rect::new(0.0, 100.0, 50.0, 300.0));
    let frame = FrameDraw {
        shift: [0.0, -100.0],
        ..UNFRAMED
    };

    // When
    let part = opaque_part(&quad, Some(item), &frame, region());

    // Then
    assert_eq!(part, Some(scissor(10, 10, 40, 29)));
}

#[test]
fn a_quad_with_a_nan_edge_or_shift_covers_nothing() {
    // Given: a quad with a NaN left edge, and a sound quad in a frame with a NaN shift
    let nan_edge = Quad::fill(Rect::new(f32::NAN, 0.0, 200.0, 200.0), OPAQUE);
    let sound = Quad::fill(Rect::new(0.0, 0.0, 200.0, 200.0), OPAQUE);
    let nan_shift = FrameDraw {
        shift: [f32::NAN, 0.0],
        ..UNFRAMED
    };

    // Then
    assert_eq!(opaque_part(&nan_edge, None, &UNFRAMED, region()), None);
    assert_eq!(opaque_part(&sound, None, &nan_shift, region()), None);
}
