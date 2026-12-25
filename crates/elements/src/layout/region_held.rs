//! The regions an update laid out (E559 P2 slice 3): each root's record
//! and each member's root (b2, a map kept with the records). A record
//! whose root is no longer a region root's box is dropped with its
//! members' entries, so none is left stale.

use vapors_dom::NodeId;

use super::RegionRecord;
use super::content::RegionContent;
use super::reuse::{OwedCopy, copied_record};
use crate::document::Document;
#[cfg(test)]
use crate::layout::BoxRect;
use crate::layout::keep::KeptBoxes;
use crate::layout::{Key, Placed};
use crate::node_map::NodeMap;

/// Where a member entry that disagrees with the records points.
pub(crate) const LOST: &str = "Regions::forget drops a record with its members' entries and keep_regions enters \
    each laid member (layout/region_held.rs); reproduce with cargo nextest run -p vapors-elements layout::region";

/// The records and member -> root entries of the standing regions.
#[derive(Clone, Default)]
pub(crate) struct Regions {
    records: NodeMap<RegionRecord>,
    roots: NodeMap<NodeId>,
    contents: NodeMap<RegionContent>,
}

impl Regions {
    /// Enters `root`'s record and content in place of any it had.
    fn enter(&mut self, root: NodeId, record: RegionRecord, content: RegionContent) {
        self.forget(root);
        self.contents.insert(root, content);
        record.members.iter().for_each(|member| {
            self.roots.insert(member.node, root);
        });
        self.records.insert(root, record);
    }

    /// Enters the copy `owed` of a standing record: its source was not
    /// laid out, so what it stands with is what it answered.
    fn copy_standing(&mut self, owed: &OwedCopy) {
        let ours = owed.ours.0;
        let standing = (
            self.records.get(&owed.theirs),
            self.contents.get(&owed.theirs),
        );
        let (Some(record), Some(content)) = standing else {
            panic!(
                "{ours:?} took the answers of {:?}, which was not laid out and has no standing record: a \
                 region root is laid out or copied before it answers (layout/region_reuse.rs); reproduce with \
                 cargo nextest run -p vapors-elements --test tests compiled_region_rows",
                owed.theirs
            );
        };
        let (record, content) = copied_record((record, content), owed.ours, &owed.pairs);
        self.enter(ours, record, content);
    }
}

impl Regions {
    /// `root`'s members' entries removed.
    fn forget(&mut self, root: NodeId) {
        self.contents.remove(&root);
        if let Some(record) = self.records.remove(&root) {
            record.members.iter().for_each(|member| {
                self.roots.remove(&member.node);
            });
        }
    }

    /// Whether no region stands.
    pub(crate) fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// `root`'s runs and paint order, when a region stands there.
    pub(crate) fn content(&self, root: NodeId) -> Option<&RegionContent> {
        self.contents.get(&root)
    }

    /// The root of the region `member` belongs to, if it is a member.
    pub(crate) fn root_of(&self, member: NodeId) -> Option<NodeId> {
        self.roots.get(&member).copied()
    }

    /// `node`'s root, the root's record and `node`'s index in it, when
    /// `node` is a member; a panic naming the fix when its entry names a
    /// root with no record, or a record that does not hold it.
    pub(crate) fn member_of(&self, node: NodeId) -> Option<(NodeId, &RegionRecord, usize)> {
        let root = self.root_of(node)?;
        let record = self.records.get(&root);
        let record = record
            .unwrap_or_else(|| panic!("member {node:?}'s root {root:?} has no record; {LOST}"));
        let index = record.members.iter().position(|m| m.node == node);
        let index = index.unwrap_or_else(|| {
            panic!("member {node:?} is not in its root {root:?}'s record; {LOST}")
        });
        Some((root, record, index))
    }

    #[cfg(test)]
    /// How many member -> root entries are held.
    pub(crate) fn roots_held(&self) -> usize {
        self.roots.len()
    }

    #[cfg(test)]
    /// `root`'s record, to alter for the debug checks' tests.
    pub(crate) fn record_mut(&mut self, root: NodeId) -> &mut RegionRecord {
        self.records.get_mut(&root).expect("a record")
    }

    #[cfg(test)]
    /// `root`'s record dropped with its entries, its box still a region
    /// root's: a lost record, for the debug check's tests.
    pub(crate) fn drop_record(&mut self, root: NodeId) {
        self.forget(root);
    }

    #[cfg(test)]
    /// The last member dropped from `root`'s record, with its entry: a
    /// stale record, for the debug check's tests.
    pub(crate) fn drop_last_member(&mut self, root: NodeId) {
        let record = self.records.get_mut(&root).expect("a record");
        let member = record.members.pop().expect("a member");
        self.roots.remove(&member.node);
    }

    #[cfg(test)]
    /// An entry naming `root` for `member`, which no record holds there:
    /// a stray entry, for the debug check's tests.
    pub(crate) fn add_stray_entry(&mut self, member: NodeId, root: NodeId) {
        self.roots.insert(member, root);
    }

    /// `root`'s record, when a region stands there.
    pub(crate) fn record(&self, root: NodeId) -> Option<&RegionRecord> {
        self.records.get(&root)
    }

    #[cfg(test)]
    /// The standing regions' records.
    pub(crate) fn records(&self) -> impl Iterator<Item = &RegionRecord> {
        self.records.values()
    }

    #[cfg(test)]
    /// Bytes the two maps hold, their spare capacity included.
    pub(crate) fn bytes(&self) -> usize {
        let records = self.records.capacity() * std::mem::size_of::<(NodeId, RegionRecord)>();
        let members: usize = self
            .records
            .values()
            .map(|r| r.members.capacity() * std::mem::size_of::<super::Member>())
            .sum();
        let contents: usize = self
            .contents
            .values()
            .map(|c| {
                c.order.capacity() * std::mem::size_of::<super::content::Entry>()
                    + c.runs.capacity() * std::mem::size_of::<super::content::RunRecord>()
            })
            .sum();
        let content_slots =
            self.contents.capacity() * std::mem::size_of::<(NodeId, RegionContent)>();
        records
            + members
            + contents
            + content_slots
            + self.roots.capacity() * std::mem::size_of::<(NodeId, NodeId)>()
    }
}

/// The kept records an update could unseat: a root no longer standing
/// as a region has had its box built again or freed.
pub(crate) enum Unseated {
    /// Every box was built: any record may be unseated.
    Every,
    /// The slots of the boxes built and the elements whose boxes were freed.
    Only {
        built: Vec<usize>,
        freed: Vec<NodeId>,
    },
}

impl Unseated {
    /// What `built` could unseat.
    pub(crate) fn of(built: &crate::layout::Rebuilt) -> Self {
        if built.every {
            return Self::Every;
        }
        let freed = built.freed.iter().filter_map(|(_, key)| match key {
            crate::layout::Key::Element(node) => Some(*node),
            crate::layout::Key::Text(..) => None,
        });
        Self::Only {
            built: built.slots.clone(),
            freed: freed.collect(),
        }
    }
}

impl KeptBoxes {
    /// Keeps `laid` (the records and contents of the roots this layout
    /// laid out), then makes the copies `owed` from the standing records
    /// of roots it did not lay out, in order, and drops every record
    /// whose root's box in `placed` is not a region root. The regions are
    /// copied only when they change while the last paint shares them;
    /// each copy is counted.
    pub(crate) fn keep_regions(
        &mut self,
        placed: &Placed,
        (laid, mut contents): (NodeMap<RegionRecord>, NodeMap<RegionContent>),
        owed: &[OwedCopy],
        unseated: &Unseated,
    ) {
        debug_assert!(
            laid.keys().all(|&root| standing(placed, root)),
            "a region laid out by this layout has no region box in it (layout/boxes.rs add_element); {LOST}"
        );
        let gone = self.regions_gone(placed, unseated);
        for root in &gone {
            self.region_rows.remove(root);
        }
        if laid.is_empty() && gone.is_empty() && owed.is_empty() {
            return;
        }
        if std::rc::Rc::strong_count(&self.regions) > 1 {
            self.region_counts.snapshot_clones += 1;
        }
        let regions = std::rc::Rc::make_mut(&mut self.regions);
        for root in gone {
            regions.forget(root);
        }
        for (root, record) in laid {
            let content = contents.remove(&root).unwrap_or_else(|| {
                panic!("region {root:?} laid out with no content (layout/region_nested.rs)")
            });
            regions.enter(root, record, content);
        }
        self.region_counts.copies += owed.len();
        for copy in owed {
            regions.copy_standing(copy);
        }
    }

    /// Panics naming the first region box in `placed` with no standing
    /// record: a root whose layout was answered without its evaluator.
    #[cfg(any(test, debug_assertions))]
    pub(crate) fn assert_regions_recorded(&self, placed: &Placed) {
        for layout_box in placed.boxes.iter().filter(|b| b.region) {
            let root = layout_box
                .element_in(0)
                .expect("a region box is an element's");
            assert!(
                self.regions.record(root).is_some(),
                "region root {root:?} was laid out with no record: its layout was answered without the region \
                 evaluator (layout/alike.rs copies refuse region boxes); reproduce with cargo nextest run -p \
                 vapors-elements layout::region"
            );
        }
    }

    /// The kept records whose root's box in `placed` is no longer a
    /// region root.
    fn regions_gone(&mut self, placed: &Placed, unseated: &Unseated) -> Vec<NodeId> {
        let checked: Vec<NodeId> = match unseated {
            Unseated::Every => self.regions.records.keys().copied().collect(),
            Unseated::Only { built, freed } => {
                let built = built
                    .iter()
                    .filter_map(|&slot| placed.boxes[slot].element_in(0));
                // a root with a row shape and no record (asked a size,
                // never laid out) is checked too, so its shape goes
                let kept = |root: &NodeId| {
                    self.regions.records.contains_key(root) || self.region_rows.contains_key(root)
                };
                built.chain(freed.iter().copied()).filter(kept).collect()
            }
        };
        self.region_counts.standing_checks += checked.len();
        checked
            .into_iter()
            .filter(|&root| !standing(placed, root))
            .collect()
    }

    #[cfg(test)]
    /// The root of the region `member` belongs to, if it is a member.
    pub(crate) fn region_root_of(&self, member: NodeId) -> Option<NodeId> {
        self.regions.root_of(member)
    }

    #[cfg(test)]
    /// How many member -> root entries are held.
    pub(crate) fn region_roots_held(&self) -> usize {
        self.regions.roots_held()
    }
}

/// Whether `root`'s box in `placed` is a region root's.
fn standing(placed: &Placed, root: NodeId) -> bool {
    let slot = placed.slots.of(Key::Element(root));
    slot.is_some_and(|slot| placed.boxes[slot].region)
}

impl Document {
    #[cfg(test)]
    /// The rects of `root`'s region's members in tree order, rebuilt from
    /// where the root is painted, or `None` when `root` is no region root.
    pub(crate) fn region_member_rects(&self, root: NodeId) -> Option<Vec<(NodeId, BoxRect)>> {
        let record = self.boxes.regions.records.get(&root)?;
        let at = *self.painted()?.rects.get(&root)?;
        let rects = record.rects(at);
        Some(record.members.iter().map(|m| m.node).zip(rects).collect())
    }
}
