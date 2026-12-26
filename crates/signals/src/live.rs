//! How many owners and reactive nodes (signals, memos, effects) the
//! runtime holds now: what a component's mount leaves and its disposal
//! takes away, for tests and counters.

use crate::runtime::with_runtime;

/// The owners and reactive nodes alive on this thread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LiveCounts {
    /// Owners not yet disposed.
    pub owners: usize,
    /// Signals, memos and effects not yet disposed.
    pub nodes: usize,
}

/// The owners and reactive nodes alive now. Walks both arenas, so it
/// costs one step per slot ever used: for tests and counters only.
#[must_use]
pub fn live_counts() -> LiveCounts {
    with_runtime(|runtime| LiveCounts {
        owners: runtime.owners.live(),
        nodes: runtime.nodes.live(),
    })
}
