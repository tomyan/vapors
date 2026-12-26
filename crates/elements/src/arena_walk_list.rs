//! A node list a subtree walk takes and puts back, so one removal after
//! another walks its subtree without making a list of its own. A list
//! keeps room for at most [`ROOM`] ids between walks: what a larger
//! walk grew is given back when it is put back.

use vapors_dom::NodeId;

/// The most ids a walk list keeps room for between walks: 8 KiB. A row
/// of the gui-bench orders page is under 40 nodes (3,000 rows removed
/// leave 117,000 nodes and ids held), so an ordinary removal stays
/// within it; a document's two lists keep at most 16 KiB.
pub(crate) const ROOM: usize = 1024;

#[derive(Default)]
pub(crate) struct WalkList(Vec<NodeId>);

impl WalkList {
    /// The list, empty, with the room the last walk left it; a list with
    /// no room yet is noted as made (`check::note_walk_list`).
    pub(crate) fn take(&mut self) -> Vec<NodeId> {
        let list = std::mem::take(&mut self.0);
        if list.capacity() == 0 {
            crate::check::note_walk_list();
        }
        list
    }

    /// Keeps `list`, emptied, for the next walk, with room for at most
    /// [`ROOM`] ids.
    pub(crate) fn put_back(&mut self, mut list: Vec<NodeId>) {
        list.clear();
        list.shrink_to(ROOM);
        self.0 = list;
    }

    /// The ids the list has room for now.
    #[cfg(test)]
    pub(crate) fn room(&self) -> usize {
        self.0.capacity()
    }
}
