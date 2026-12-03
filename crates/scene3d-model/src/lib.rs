//! The 3D scene's value types: colours, transforms, views, projections,
//! shading, lights and camera handles, with the [`SceneError`] their
//! constructors refuse with. It depends on glam alone, so a crate that
//! must not build naga (the material check in `vapors-scene3d`) can hold
//! them (`docs/plans/one-tree.md`, D3). `vapors-scene3d` re-exports every
//! item at its old path; its conventions (right-handed, column vectors,
//! clip depth 0 to 1) are this crate's.
//!
//! Types that `vapors-scene3d` builds through crate-private paths
//! (`NodeId`, `GeometryHandle`, `Geometry`, `GeometryId`, `MaterialId`)
//! stay there: Rust has no friend crates, so moving them would need new
//! public constructors.

mod camera_handle;
mod colour;
mod error;
mod light;
mod projection;
mod shading;
mod transform;
mod view;

pub use camera_handle::CameraHandle;
pub use colour::Colour;
pub use error::SceneError;
pub use light::{Ambient, Light, MAX_LIGHTS};
pub use projection::{Projection, project, view_projection};
pub use shading::Shading;
pub use transform::Transform;
pub use view::View;
