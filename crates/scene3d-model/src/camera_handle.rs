//! The name a camera node holds.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

/// The name a camera node holds and the scene root points at to make
/// that camera active (`docs/plans/3d-2.md`, decision 2). Each call to
/// [`CameraHandle::new`] gives a handle no other call in the process
/// gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CameraHandle(u64);

static NEXT_CAMERA: AtomicU64 = AtomicU64::new(0);

impl CameraHandle {
    /// A handle unique in this process.
    // No `Default`: each call returns a different value, and a handle
    // must come from an explicit `new` so two defaults never look equal.
    #[allow(clippy::new_without_default)]
    #[must_use]
    pub fn new() -> Self {
        Self(NEXT_CAMERA.fetch_add(1, Ordering::Relaxed))
    }
}

impl fmt::Display for CameraHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "camera handle {}", self.0)
    }
}
