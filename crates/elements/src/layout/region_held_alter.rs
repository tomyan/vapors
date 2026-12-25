//! The standing regions altered by the debug checks' tests
//! (`region_held.rs`).

use vapors_dom::NodeId;

use super::Regions;
use crate::layout::region::RegionRecord;

impl Regions {
    /// How many member -> root entries are held.
    pub(crate) fn roots_held(&self) -> usize {
        self.roots.len()
    }

    /// `root`'s record, to alter for the debug checks' tests.
    pub(crate) fn record_mut(&mut self, root: NodeId) -> &mut RegionRecord {
        self.records.get_mut(&root).expect("a record")
    }

    /// `root`'s record dropped with its entries, its box still a region
    /// root's: a lost record, for the debug check's tests.
    pub(crate) fn drop_record(&mut self, root: NodeId) {
        let _held = self.forget(root);
    }

    /// The last member dropped from `root`'s record, with its entry: a
    /// stale record, for the debug check's tests.
    pub(crate) fn drop_last_member(&mut self, root: NodeId) {
        let record = self.records.get_mut(&root).expect("a record");
        let member = record.members.pop().expect("a member");
        self.roots.remove(&member.node);
    }

    /// An entry naming `root` for `member`, which no record holds there:
    /// a stray entry, for the debug check's tests.
    pub(crate) fn add_stray_entry(&mut self, member: NodeId, root: NodeId) {
        self.roots.insert(member, root);
    }
}
