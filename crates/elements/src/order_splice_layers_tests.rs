use super::parts;
use crate::paint_order::{Stacking, Stackings};

#[test]
fn a_run_is_cut_where_positioned_and_in_flow_slots_meet() {
    // Given: slots 0, 1 in flow, 2, 3 positioned, 4 in flow
    let positioned = Stacking {
        positioned: true,
        ..Stacking::default()
    };
    let stackings = Stackings::from_slots(vec![
        Some(Stacking::default()),
        Some(Stacking::default()),
        Some(positioned),
        Some(positioned),
        Some(Stacking::default()),
    ]);

    // When
    let cut = parts(&stackings, &[0, 1, 2, 3, 4], 0..5);

    // Then
    assert_eq!(cut, vec![(0..2, false), (2..4, true), (4..5, false)]);
}
