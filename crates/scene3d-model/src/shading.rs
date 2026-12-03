//! How a mesh is shaded: its colour as it is, or lit by the scene's
//! lights (`docs/plans/lighting.md`, LT3).

/// A mesh's shading, a closed set (the first two material kinds, parity plan M1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shading {
    /// Its colour times the vertex shade, as it has always drawn.
    #[default]
    Unlit,
    /// Ambient and Lambert diffuse over the
    /// scene's lights, in linear light, times the vertex shade. Its
    /// geometry needs normals (`vapors_scene3d::Meshes::lit_geometry`).
    Lit,
    /// [`Shading::Lit`] and a Blinn-Phong specular highlight: white
    /// light times the light's colour and falloff, from the eye the
    /// active camera gives (its position under a perspective projection,
    /// its backward axis under an orthographic one).
    Glossy,
}
