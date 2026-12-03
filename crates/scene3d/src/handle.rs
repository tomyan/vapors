//! Names for scene nodes.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

/// A node in one [`crate::Scene`]. The generation changes each time a
/// slot is reused, so the id of a removed node is refused as stale
/// rather than naming whichever node took its slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId {
    pub(crate) scene: u64,
    pub(crate) index: u32,
    pub(crate) generation: u32,
}

static NEXT_SCENE: AtomicU64 = AtomicU64::new(0);

/// A scene id unique in this process, carried by every [`NodeId`] the
/// scene returns.
pub(crate) fn next_scene_id() -> u64 {
    NEXT_SCENE.fetch_add(1, Ordering::Relaxed)
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "node {}v{}", self.index, self.generation)
    }
}
