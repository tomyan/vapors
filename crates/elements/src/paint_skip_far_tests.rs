//! Rows taken as near though far from the view, so that paint refuses
//! their boxes at the update that shows them.

use crate::MAX_CLIP_CHAIN;
use crate::paint_skip_page::{element, painted_page};

#[test]
fn a_far_row_whose_clip_chain_is_too_long_is_refused_when_it_is_shown() {
    // Given: rows at the limit, so one link more is refused
    let nests = (0..MAX_CLIP_CHAIN)
        .find(|&nests| painted_page(nests).last().longest_clip_chain() == MAX_CLIP_CHAIN)
        .expect("a page at the limit");
    let mut page = painted_page(nests);

    // When
    page.insert("row");
    let cut = element(&mut page.doc, page.shown[40], "cut");
    element(&mut page.doc, cut, "cell");
    let refusal = page.refusal();

    // Then
    let links = format!("{} links", MAX_CLIP_CHAIN + 1);
    let refusal = refusal.expect("refused at the show, far from the view");
    assert!(refusal.contains(&links), "{refusal}");
}
