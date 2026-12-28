use super::super::KeptHits;
use super::super::members::Shapes;

#[test]
#[should_panic(expected = "the kept hits note label 5 in frame 0, whose list holds no hit")]
fn a_relabel_of_a_label_noted_with_no_hits_is_refused() {
    // Given: label 5 noted in frame 0, whose list is empty
    let mut hits = KeptHits::default();
    hits.frames.insert(5, 0);
    hits.by_frame.insert(0, Vec::new());

    // When
    hits.relabel(&[(5, 6)]);
}

/// Kept hits holding one hit, in frame 0, under `label`.
fn one_hit_under(label: u64) -> KeptHits {
    let rect = crate::layout::BoxRect {
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 10.0,
    };
    let mut hits = KeptHits::default();
    hits.put(
        label,
        std::iter::once((0, (vapors_dom::NodeId(1), rect))),
        (None, None),
    );
    hits
}

#[test]
fn hits_in_the_same_order_under_another_label_are_named_by_the_check() {
    // Given: the same hit, kept under label 5 and gathered under 6, so
    // the hits in order are equal and only the labels show the stale one
    let (kept, gathered) = (one_hit_under(5), one_hit_under(6));
    assert_eq!(kept.hits(), gathered.hits());

    // When
    let differing = kept.first_label_differing(&gathered);

    // Then
    assert_eq!(
        differing.as_deref(),
        Some("kept hits' label 5: in frame Some(0), gathered afresh None")
    );
    assert_eq!(kept.first_label_differing(&one_hit_under(5)), None);
}

#[test]
fn a_relabel_moves_the_rounded_clip_its_hits_are_under() {
    // Given: label 5's hits under the rounded clip of box 3, label 6's
    // under none, relabelled 5 to 7 and 6 to 5
    let rect = crate::layout::BoxRect {
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 10.0,
    };
    let mut hits = KeptHits::default();
    let hit = |node| std::iter::once((0, (vapors_dom::NodeId(node), rect)));
    hits.put(5, hit(1), (Some(3), None));
    hits.put(6, hit(2), (None, None));

    // When
    hits.relabel(&[(5, 7), (6, 5)]);

    // Then
    assert_eq!(hits.rounded.get(&7), Some(&3));
    assert_eq!(hits.rounded.get(&5), None);
}

#[test]
fn a_relabel_moves_the_rounded_border_box_its_element_has() {
    // Given: label 5's element has a rounded border box, label 6's none,
    // relabelled 5 to 7 and 6 to 5
    let rect = crate::layout::BoxRect {
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 10.0,
    };
    let shape = (vapors_dom::NodeId(1), rect, [4.0; 4]);
    let mut hits = KeptHits::default();
    let hit = |node| std::iter::once((0, (vapors_dom::NodeId(node), rect)));
    hits.put(5, hit(1), (None, Some(shape)));
    hits.put(6, hit(2), (None, None));

    // When
    hits.relabel(&[(5, 7), (6, 5)]);

    // Then
    assert_eq!(hits.shaped.get(&7), Some(&Shapes::Own(shape)));
    assert_eq!(hits.shaped.get(&5), None);
}

#[test]
fn a_relabel_moves_the_rounded_border_boxes_of_region_members() {
    // Given: label 5 holds a root's hit and two rounded members', label
    // 6 one hit, relabelled 5 to 7 and 6 to 5
    let rect = crate::layout::BoxRect {
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 10.0,
    };
    let shapes = [2, 3].map(|node| (vapors_dom::NodeId(node), rect, [4.0; 4]));
    let mut hits = KeptHits::default();
    let hit = |node| (0, (vapors_dom::NodeId(node), rect));
    hits.put(5, [hit(1), hit(2), hit(3)].into_iter(), (None, None));
    hits.put_member_shapes(5, &shapes);
    hits.put(6, std::iter::once(hit(4)), (None, None));

    // When
    hits.relabel(&[(5, 7), (6, 5)]);

    // Then
    assert_eq!(hits.shaped.get(&7), Some(&Shapes::Members(shapes.to_vec())));
    assert_eq!(hits.shaped.get(&5), None);
}

#[test]
fn hits_that_differ_only_in_a_rounded_border_box_are_named_by_the_check() {
    // Given: the same hit under the same label, kept with 4px corners and
    // gathered afresh with 6px
    let rect = crate::layout::BoxRect {
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 10.0,
    };
    let hit = || std::iter::once((0, (vapors_dom::NodeId(1), rect)));
    let (mut kept, mut gathered) = (KeptHits::default(), KeptHits::default());
    kept.put(
        5,
        hit(),
        (None, Some((vapors_dom::NodeId(1), rect, [4.0; 4]))),
    );
    gathered.put(
        5,
        hit(),
        (None, Some((vapors_dom::NodeId(1), rect, [6.0; 4]))),
    );

    // When
    let differing = kept.first_label_differing(&gathered);

    // Then
    assert_eq!(
        differing.as_deref(),
        Some(
            "kept hits: the same labels and frames, other hits, rounded clips or rounded \
             border boxes under them"
        )
    );
}
