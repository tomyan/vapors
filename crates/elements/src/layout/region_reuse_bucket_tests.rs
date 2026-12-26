//! Region roots looked up by fingerprint (E559 P2, E606-R10): a region
//! root's fingerprint is part of its lookup hash while reuse is on, so a
//! root is compared only with earlier roots whose fingerprint matches;
//! the member walk still decides, and refuses a forced collision.

use super::reuse_tests::page;
use crate::layout::region::parity::assert_as_off;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "a region root's fingerprint is in its alike-lookup hash while reuse is on, and a match is \
    walked in full (layout/alike_hash.rs, layout/region_nested_reuse.rs); reproduce: \
    cargo nextest run -p vapors-elements layout::region::reuse_bucket";

const ADA: &[(&str, &str)] = &[("line", "Ada")];
const BOB: &[(&str, &str)] = &[("line", "Bob")];

#[test]
fn cards_sharing_a_lookup_key_but_not_a_fingerprint_are_never_compared() {
    // Given: each card in a row; the roots' boxes are alike, their texts not
    let (off, on) = (
        page(&[ADA, BOB], true, |doc| doc.boxes.regions_off = true),
        page(&[ADA, BOB], true, |doc| doc.boxes.regions_off = false),
    );

    // Then
    assert_as_off(&off, &on, FIX);
    let counts = on.boxes.region_counts;
    assert_eq!(
        counts.comparisons, 0,
        "a root compared with one of another fingerprint; {FIX}"
    );
    assert_eq!(counts.copies, 0, "{FIX}");
}

#[test]
fn a_forced_fingerprint_collision_is_walked_and_refused() {
    // Given: every fingerprint the same
    let collide = |doc: &mut crate::document::Document| {
        doc.boxes.regions_off = false;
        doc.boxes.region_fingerprints_collide = true;
    };
    let (off, on) = (
        page(&[ADA, BOB], true, |doc| doc.boxes.regions_off = true),
        page(&[ADA, BOB], true, collide),
    );

    // Then: compared, walked, refused
    assert_as_off(&off, &on, FIX);
    let counts = on.boxes.region_counts;
    assert!(counts.comparisons >= 1, "{FIX}");
    assert!(
        counts.member_walks >= 1,
        "the collision was not walked; {FIX}"
    );
    assert_eq!(counts.copies, 0, "a collision took a copy; {FIX}");
}

#[test]
fn equal_cards_still_find_each_other() {
    // Given / When
    let on = page(&[ADA, ADA], true, |doc| doc.boxes.regions_off = false);

    // Then
    assert_eq!(on.boxes.region_counts.copies, 1, "{FIX}");
}
