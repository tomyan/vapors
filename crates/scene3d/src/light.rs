//! The scene's lights: its ambient level, its light nodes, and the
//! check a light node passes when it is added (`docs/plans/lighting.md`, LT2).

use crate::{Ambient, Light, MAX_LIGHTS, NodeId, NodeKind, Scene, StoreError};

impl Scene {
    /// Sets the ambient level; the renderer writes the lights uniform
    /// when it changes.
    pub fn set_ambient(&mut self, ambient: Ambient) {
        self.ambient = ambient;
    }

    /// The ambient level.
    #[must_use]
    pub fn ambient(&self) -> Ambient {
        self.ambient
    }

    /// Every light node with its light, parents before children.
    #[must_use]
    pub fn lights(&self) -> Vec<(NodeId, Light)> {
        self.subtree(self.root())
            .into_iter()
            .filter_map(|id| match self.node(id).map(|node| &node.kind) {
                Ok(NodeKind::Light(light)) => Some((id, *light)),
                _ => None,
            })
            .collect()
    }

    /// Refuses a light that fails [`Light::check`], or one past
    /// [`MAX_LIGHTS`]; any other kind passes.
    pub(crate) fn check_light(&self, kind: &NodeKind) -> Result<(), StoreError> {
        let NodeKind::Light(light) = kind else {
            return Ok(());
        };
        light.check().map_err(StoreError::Light)?;
        if self.lights().len() >= MAX_LIGHTS {
            return Err(StoreError::TooManyLights);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "light_tests.rs"]
mod tests;
