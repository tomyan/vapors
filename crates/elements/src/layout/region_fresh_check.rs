//! Fresh-record parity (E606-RU): the debug build's fresh layout
//! (`layout_check.rs`) evaluates every region with nothing shared, no
//! alike copy and no kept cache; each kept record, evaluated or copied
//! from an alike root's (`region_reuse.rs`), must be the fresh one:
//! the same members and runs in the same order, placed alike within
//! the layout check's tolerance.

use super::RegionRecord;
use super::content::RegionContent;
use super::held::Regions;
use crate::layout::layout_check::{FreshRegions, within};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "a kept region record must be the one a fresh evaluation makes: a copied record's members are \
    mapped by position from an alike root's (layout/region_reuse.rs), an evaluated one is kept by keep_regions \
    (layout/region_held.rs); reproduce with cargo nextest run -p vapors-elements layout::region";

impl Regions {
    /// Panics naming the first kept record that differs from the fresh
    /// layout's record of its root.
    pub(crate) fn assert_as_fresh(&self, fresh: &FreshRegions) {
        let Some((records, contents)) = fresh else {
            return;
        };
        for record in self.records() {
            let root = record.root;
            let fresh = records
                .get(&root)
                .unwrap_or_else(|| panic!("{root:?} has a kept record and none freshly; {FIX}"));
            assert_members(record, fresh);
            let (kept, made) = (
                self.content(root).expect("a record's content"),
                &contents[&root],
            );
            assert_content(root, (kept, made), record.members.len());
        }
    }
}

fn assert_members(kept: &RegionRecord, fresh: &RegionRecord) {
    let root = kept.root;
    assert_eq!(
        kept.members.len(),
        fresh.members.len(),
        "{root:?}: members kept and fresh; {FIX}"
    );
    let terms = kept.members.len() + 1;
    for (at, (a, b)) in kept.members.iter().zip(&fresh.members).enumerate() {
        let placed = (0..2).all(|i| {
            within(a.location[i], b.location[i], terms) && within(a.size[i], b.size[i], terms)
        });
        let same = (
            a.node,
            a.slot,
            a.parent,
            a.padding,
            a.border,
            a.takes_pointer,
            a.visible,
        ) == (
            b.node,
            b.slot,
            b.parent,
            b.padding,
            b.border,
            b.takes_pointer,
            b.visible,
        );
        assert!(
            placed && same,
            "{root:?} member {at}: kept {a:?}, fresh {b:?}; {FIX}"
        );
    }
}

fn assert_content(
    root: vapors_dom::NodeId,
    (kept, fresh): (&RegionContent, &RegionContent),
    members: usize,
) {
    assert_eq!(
        kept.order, fresh.order,
        "{root:?}: paint order kept and fresh; {FIX}"
    );
    assert_eq!(
        kept.runs.len(),
        fresh.runs.len(),
        "{root:?}: runs kept and fresh; {FIX}"
    );
    let terms = members + kept.runs.len() + 1;
    for (at, (a, b)) in kept.runs.iter().zip(&fresh.runs).enumerate() {
        let placed = (0..2).all(|i| {
            within(a.location[i], b.location[i], terms) && within(a.size[i], b.size[i], terms)
        });
        let same = a.parent == b.parent && a.run.text == b.run.text;
        assert!(
            placed && same,
            "{root:?} run {at}: kept at {:?} {:?} {:?}, fresh at {:?} {:?} {:?}; {FIX}",
            a.location,
            a.size,
            a.run.text,
            b.location,
            b.size,
            b.run.text
        );
    }
}
