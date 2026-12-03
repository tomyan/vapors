//! Setting and reading a mesh's [`Shading`] (`docs/plans/lighting.md`, LT3).

use crate::{NodeId, NodeKind, Scene, Shading, StoreError};

impl Scene {
    /// Sets mesh `id`'s shading.
    ///
    /// # Errors
    ///
    /// [`StoreError::Stale`], or [`StoreError::NotMesh`] for a group,
    /// camera or light.
    pub fn set_shading(&mut self, id: NodeId, shading: Shading) -> Result<(), StoreError> {
        let node = self.node_mut(id)?;
        if !matches!(node.kind, NodeKind::Mesh { .. }) {
            return Err(StoreError::NotMesh(id, "set_shading"));
        }
        node.shading = shading;
        Ok(())
    }

    /// `id`'s shading: [`Shading::Unlit`] unless set, and for a node
    /// that is not a mesh.
    ///
    /// # Errors
    ///
    /// [`StoreError::Stale`].
    pub fn shading(&self, id: NodeId) -> Result<Shading, StoreError> {
        Ok(self.node(id)?.shading)
    }
}

#[cfg(test)]
#[path = "shading_tests.rs"]
mod tests;
