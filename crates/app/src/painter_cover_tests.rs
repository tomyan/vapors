use super::*;

fn scissor(x: u32, y: u32, width: u32, height: u32) -> Scissor {
    Scissor {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn the_strips_and_the_covered_part_tile_the_region() {
    // Given
    let (region, covered) = (scissor(10, 10, 100, 50), scissor(20, 15, 30, 40));

    // When
    let strips = strips(region, covered);

    // Then
    assert_eq!(
        strips,
        vec![
            scissor(10, 10, 100, 5),
            scissor(10, 55, 100, 5),
            scissor(10, 15, 10, 40),
            scissor(50, 15, 60, 40),
        ]
    );
    let area: u64 = strips.iter().map(|s| area(*s)).sum();
    assert_eq!(area + self::area(covered), self::area(region));
}

#[test]
fn a_region_covered_whole_has_no_strips() {
    let region = scissor(10, 10, 100, 50);
    assert_eq!(strips(region, region), vec![]);
}

#[test]
fn only_quad_and_shadow_batches_before_the_occluder_are_hidden() {
    // Given
    let cover = Cover::new(5, scissor(0, 0, 10, 10), scissor(0, 0, 10, 10));
    let quads = Run::Quads(vec![]);

    // Then
    assert!(cover.hides(4, &quads));
    assert!(cover.hides(4, &Run::Shadows(vec![])));
    assert!(!cover.hides(4, &Run::Texts(vec![])));
    assert!(!cover.hides(5, &quads), "the occluder's own batch is drawn");
    assert!(!cover.hides(6, &quads));
}
