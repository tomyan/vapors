//! The 3D scene in `.wisp` (`docs/plans/3d-2.md`, row 4 and decision
//! 1): `<Scene>`, `<Group>`, `<Mesh>`, `<Camera>` and `<Light>`, Rust components
//! with typed props, mounted through the compiler's component-tag path
//! like any child component.
//!
//! ```html
//! <gpu-surface name="view"></gpu-surface>
//! <Scene scene={Some(scene)} surface={Some(surface)} camera={Some(eye)}>
//!   <Camera handle={Some(eye)} projection={Some(lens)} transform={back} />
//!   (`lens` a `Signal<Projection>`: a zoom is a lens change)
//!   <Group transform={spin}>
//!     <Mesh geometry={Some(cube)} class="hull" class:lit={lit} />
//!   </Group>
//! </Scene>
//! ```
//!
//! Each component keeps one anchor element, tagged `scene`, `group`,
//! `mesh`, `camera` or `light` and made from a `StyleKey`: the one the compiler
//! passes as the `anchor` prop for a tag carrying `class`, `class:` or
//! `style` (`docs/plans/css-for-3d.md`, C1), or else the component's
//! own (`own_keys.rs`). The user-agent sheet gives those tags
//! `display: none`, so an anchor has no box, no paint and no place in
//! the accessibility tree. Each anchor's used style is a `SceneUsed`
//! (vapors-elements; C2), and a declaration its tag does not read is
//! refused at the update. A mesh's colour and visibility are its
//! anchor's computed `color` and `visibility`, inherited from the HTML
//! around the scene where no rule declares them (C3). The anchor is the component's identity in the document: its
//! children, and the `{if}` and `{for}` blocks among them, are placed in
//! it, and a node component finds its parent scene node from the
//! anchor it is placed in, at mount and at any later rebuild of a block.
//!
//! Each node is added to the scene at mount. `transform` is a signal
//! whose values the document holds on the anchor
//! (`Dom::set_scene_transform`, docs/plans/one-tree.md D1); the store's
//! `add` takes the first value at mount, the anchor's sink is the only
//! writer of the mounted node's transform after it, and an equal value
//! writes nothing. A mesh's appearance
//! follows its anchor's restyle. A change
//! writes that node alone and invalidates the surface, so the next
//! frame writes that node's uniform (80 bytes; a transform: its
//! subtree's; a visibility change alone: none), uploads no geometry,
//! and counts the scene's draws in `FrameCounts::surfaces`.
//!
//! A required prop is an `Option`, refused at mount when `None`, since
//! a parent's props struct takes every unset prop from `Default`. Markup
//! that is not a node component, inside `<Scene>` or `<Group>`, is
//! refused: the anchor would hide it.
//!
//! A `<Scene>` answers the pointer's hits on its surface
//! (`Dom::watch_hits`, docs/plans/css-for-3d.md C4): the mesh `pick`
//! finds through the camera is the target as its anchor, so `:hover`,
//! `:active`, `cursor` and pointer events reach mesh anchors and bubble
//! through the group and scene anchors. A mesh whose anchor's
//! `pointer-events` is `none` or which is hidden is passed over; a mesh
//! the application added to the scene itself blocks the pointer, the
//! surface being the target there. The document tests the hover again
//! after a transform change when the pointer is over the scene.
//!
//! Disposing a component's owner (an `{if}` hiding it, a `{for}`
//! dropping its row, `unmount`) removes its node and the subtree under
//! it, and invalidates the surface. Keeping identity across a keyed
//! reorder and releasing geometry are row 5.

mod camera;
mod children;
mod component;
mod group;
mod hits;
mod light;
mod mesh;
mod node;
mod own_keys;
mod placement;
mod scene;
mod transform;

pub use camera::{Camera, CameraProps};
pub use group::{Group, GroupProps};
pub use light::{Light, LightProps};
pub use mesh::{Mesh, MeshProps};
// RELAXED: public only for the store-follows check in
// tests/support/follows.rs, which integration tests reach as an outside
// crate; hidden from the docs, so not offered as API. Retired with the
// placement table in D2 (docs/plans/one-tree.md).
#[doc(hidden)]
pub use placement::scene_node;
pub use scene::{Scene, SceneProps};
