use taffy::{Dimension, Size, Style};

use super::*;

const HIDDEN_ASKED: crate::layout::asked::Asked = crate::layout::asked::Asked {
    input: taffy::LayoutInput::HIDDEN,
    in_block: false,
    answered: None,
};

/// One element box whose width is a calc handle at `address`.
fn with_calc(address: usize) -> Vec<LayoutBox> {
    let style = Style {
        size: Size {
            width: Dimension::calc(address as *const ()),
            height: Dimension::auto(),
        },
        ..Style::default()
    };
    vec![LayoutBox::new(
        Content::Element(NodeId(7)),
        std::rc::Rc::new(style),
    )]
}

/// Keeps `placed` at scale 1 as an update that built every box would.
fn keep_every(kept: &mut KeptBoxes, placed: Placed) {
    let built = crate::layout::Rebuilt::every(&placed.boxes).slots;
    kept.keep(placed, 1.0, &built);
}

#[test]
fn lending_to_an_update_that_built_no_box_lends_nothing() {
    // Given: kept boxes; html became display: none, so no box
    let mut kept = KeptBoxes::default();
    keep_every(&mut kept, crate::layout::slots::tests::churned());

    // When
    let lent = kept.lend(&mut Placed::default(), 1.0, &|_| true);

    // Then
    assert_eq!(lent, 0);
}

#[test]
fn the_kept_box_of_a_node_is_its_element_box_and_a_removed_node_has_none() {
    // Given: boxes after three updates, with text runs; nodes 10, 11
    // and 13 were removed
    let mut kept = KeptBoxes::default();

    // When
    keep_every(&mut kept, crate::layout::slots::tests::churned());

    // Then
    for node in [1, 12, 14].map(NodeId) {
        let content = kept.element(node).map(|b| &b.content);
        assert!(content == Some(&Content::Element(node)), "{node:?}");
    }
    for node in [10, 11, 13].map(NodeId) {
        assert!(kept.element(node).is_none(), "{node:?}");
    }
}

#[test]
fn a_restyled_box_holding_a_calc_is_lent_nothing_even_when_the_address_matches() {
    // Given: the last update's box and this one's share a handle
    // address, as a freed and reused allocation would make them
    let mut kept = KeptBoxes::default();
    keep_every(&mut kept, Slots::default().place(with_calc(0x1000)));
    let mut placed = kept.place(with_calc(0x1000));

    // When: the element was restyled, its calc may have changed
    let lent = kept.lend(&mut placed, 1.0, &|_| false);

    // Then
    assert_eq!(lent, 0);
}

#[test]
fn an_unrestyled_box_holding_a_calc_is_lent_its_cache() {
    // Given
    let mut kept = KeptBoxes::default();
    keep_every(&mut kept, Slots::default().place(with_calc(0x1000)));
    let mut placed = kept.place(with_calc(0x1000));

    // When
    let lent = kept.lend(&mut placed, 1.0, &|_| true);

    // Then
    assert_eq!(lent, 1);
}

#[test]
fn a_lent_box_takes_the_inputs_the_kept_box_was_asked_with_its_cache() {
    // Given: the kept box was asked once
    let mut kept = KeptBoxes::default();
    let mut boxes = with_calc(0x1000);
    boxes[0].asked.push(HIDDEN_ASKED);
    keep_every(&mut kept, Slots::default().place(boxes));
    let mut placed = kept.place(with_calc(0x1000));

    // When
    kept.lend(&mut placed, 1.0, &|_| true);

    // Then
    assert_eq!(placed.boxes[0].asked.as_slice(), [HIDDEN_ASKED]);
}

/// One element box, a leaf, standing as a region root when `region`.
fn leaf(region: bool) -> Vec<LayoutBox> {
    let mut leaf = LayoutBox::new(
        Content::Element(NodeId(7)),
        std::rc::Rc::new(Style::default()),
    );
    leaf.region = region;
    vec![leaf]
}

#[test]
fn a_leaf_box_rebuilt_as_a_region_root_is_lent_nothing() {
    // Given: the last update's box was a leaf with no region, as a
    // deferred row's own box alone is; this update's box in its slot is
    // the same leaf standing as a region root, as the row built is when
    // it is a node-free root
    let mut kept = KeptBoxes::default();
    keep_every(&mut kept, Slots::default().place(leaf(false)));
    let mut placed = kept.place(leaf(true));

    // When
    let lent = kept.lend(&mut placed, 1.0, &|_| true);

    // Then: the region root is laid out, so its evaluator records it
    assert_eq!(
        lent, 0,
        "a region root takes no answer its box gave as no region"
    );
}

#[test]
fn a_leaf_box_rebuilt_alike_is_lent_its_cache() {
    // Given: the same leaf in both updates, a region root or not
    for region in [false, true] {
        let mut kept = KeptBoxes::default();
        keep_every(&mut kept, Slots::default().place(leaf(region)));
        let mut placed = kept.place(leaf(region));

        // When
        let lent = kept.lend(&mut placed, 1.0, &|_| true);

        // Then
        assert_eq!(lent, 1, "region {region}: the unchanged box is lent");
    }
}

#[test]
fn a_region_root_rebuilt_as_a_leaf_with_no_region_is_lent_nothing() {
    // Given: the last update's box stood as a region root; this update's
    // box in its slot is the same leaf with no region, as a row built
    // and then deferred again is
    let mut kept = KeptBoxes::default();
    keep_every(&mut kept, Slots::default().place(leaf(true)));
    let mut placed = kept.place(leaf(false));

    // When
    let lent = kept.lend(&mut placed, 1.0, &|_| true);

    // Then
    assert_eq!(
        lent, 0,
        "a box with no region takes no answer its region root gave"
    );
}
