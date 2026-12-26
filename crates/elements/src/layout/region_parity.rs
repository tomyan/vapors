//! What "as with regions off" means for a page after edits (E559 P2
//! slice 7): every item drawn with its clip, each element's border box
//! and padding origin, the hit at each pixel centre, and the box count
//! less the members; a standing region's kept record equal to P1's
//! record of the regions-off page but for slots.

use vapors_dom::NodeId;
use vapors_scene::{Item, TextId};

use crate::document::Document;
use crate::layout::region::Member;

/// Each item drawn, first first, with its clip; a text run's id replaced
/// by its string.
pub(crate) fn drawn(doc: &Document) -> Vec<String> {
    let painted = doc.painted().expect("painted");
    let items = painted.scene().items().map(|(mut item, clip)| {
        let mut string = String::new();
        if let Item::Text { text, .. } = &mut item {
            painted.text(*text).text().clone_into(&mut string);
            *text = TextId(0);
        }
        format!("{item:?} {string:?} {clip:?}")
    });
    items.collect()
}

/// Each element's border box and padding origin, in document order.
pub(crate) fn positions(doc: &Document) -> Vec<String> {
    let painted = doc.painted().expect("painted");
    let place = |node: NodeId| {
        format!(
            "{node:?} {:?} {:?}",
            painted.border_box(node),
            painted.padding_origin(node)
        )
    };
    doc.elements().into_iter().map(place).collect()
}

/// The hit at each pixel centre of the top-left 220 by 80 px.
pub(crate) fn hits(doc: &Document) -> Vec<Option<NodeId>> {
    let painted = doc.painted().expect("painted");
    let centres =
        (0..80u8).flat_map(|y| (0..220u8).map(move |x| [f32::from(x) + 0.5, f32::from(y) + 0.5]));
    centres.map(|at| painted.hit(at)).collect()
}

/// The boxes placed: every slot not vacant.
pub(crate) fn boxes(doc: &Document) -> usize {
    let placed = &doc.boxes.placed.boxes;
    let vacant =
        |b: &&crate::layout::LayoutBox| matches!(b.content, crate::layout::Content::Vacant);
    placed.iter().filter(|b| !vacant(b)).count()
}

/// Panics naming the first way `on` (regions on) differs from `off`, the
/// same page with regions off; `fix` names where to look.
pub(crate) fn assert_as_off(off: &Document, on: &Document, fix: &str) {
    assert_eq!(drawn(on), drawn(off), "items drawn; {fix}");
    assert_eq!(positions(on), positions(off), "positions; {fix}");
    assert_eq!(hits(on), hits(off), "hits; {fix}");
    for record in on.boxes.regions.records() {
        let formed = off.region_record(record.root).unwrap_or_else(|refused| {
            panic!(
                "region {:?} stands with regions on, refused off: {refused:?}; {fix}",
                record.root
            )
        });
        assert_eq!(
            slotless(&record.members),
            slotless(&formed.members),
            "record of {:?}; {fix}",
            record.root
        );
    }
}

/// `members` with each slot cleared.
fn slotless(members: &[Member]) -> Vec<Member> {
    members
        .iter()
        .map(|member| Member { slot: 0, ..*member })
        .collect()
}
