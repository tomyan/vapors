# One document tree for HTML, SVG and 3D: thin slices

Status: plan, 2026-11-29 (lead entry 157). Read from `origin/main` at
`c08dd99c`. Slice T1 is built on the branch that adds this file; the
other slices are proposals. No number here was measured for this
document; each slice names what it measures.

Direction this follows (Tom, through the lead's rendering roadmap of
2026-11-27, "Agreed direction"): one document tree for HTML, SVG and
3D, each 3D object a document node; live panels drawn directly at
output resolution by default, a reusable texture only where an author
opts in and a measurement shows a gain; depth, paint order and hit
testing unified; the mixed-scene benchmark (an opaque 3D object moving
across an interactive panel and a vector annotation) as the test; GPU
time, GPU memory and release binary size measured. Parity work keeps
priority: every slice here stays on its branch until the lead
coordinates the merge.

Related plans, not repeated here: `flat-scene.md` (F8 the scene in the
one pass, F9 primitives under a scene node, F11 projective transforms,
F12 HTML inside a scene), `css-for-3d.md` (C1 to C8),
`docs/vision/target-state-3d.md` (`<Panel>`, route T textures).

## 1. Where main stands

| Part | Today | Where |
|---|---|---|
| Tree | A scene node is an inert `display: none` anchor element (`scene`, `group`, `mesh`, `camera`, `light`) in the `Document`. Its transform, geometry, material and shading are in a second tree, `vapors_scene3d::Scene`, linked by a `data-scene3d-node` attribute and a thread-local table | `crates/scene3d-components/src/node.rs`, `placement.rs`; `crates/scene3d/src/store.rs`, `node.rs` |
| Style | One cascade. A mesh anchor's computed `color` and `visibility` are pushed into the store by an appearance sink | `scene3d-components/src/mesh.rs:110-130` |
| Drawing | HTML, text, images and SVG shapes are drawn directly in one pass on the swapchain view. A scene is drawn by `SceneRenderer` in its own pass into its own `Rgba8Unorm` texture with its own depth, cleared to transparent, and that texture is composited as one alpha-blended quad at the `gpu-surface` element's place in paint order | `crates/scene3d-gpu/src/draw.rs:154-190`; `crates/app/src/painter_surfaces.rs` |
| Occlusion | By paint order of the whole scene texture against 2D content. A mesh covers HTML painted before the surface; HTML painted after the surface covers every mesh. There is no depth between a mesh and a 2D element | as above |
| Hits | 2D hit test over kept hits in paint order; a hit on a surface with a watched scene asks the scene (a CPU ray) and is retargeted to the mesh's anchor; where the scene answers nothing the surface element is the target | `crates/elements/src/events_hit.rs`, `scene_hit.rs`; `scene3d-components/src/hits.rs` |
| Invalidation | A node's transform or appearance change invalidates its surface: the whole scene texture is rendered again, one uniform slot written; the 2D batches around it are kept | `scene3d-components/src/node.rs:69-85`; `painter_surface_backing.rs` |
| Measures | CPU counters per update and frame (`UpdateCounts`, `FrameCounts`), `GpuTimer` per frame, heap per element. No resident GPU memory figure, no release-size record | `crates/elements/src/update_counts.rs`, `crates/app/src/painter_counts.rs`, `crates/renderer/src/gpu_timer.rs` |

What the first mixed case needs that main lacks: a 3D object in front
of live HTML and SVG has to lie on a surface painted over them, and a
surface that takes the pointer hides them from it, while one with
`pointer-events: none` is not hit at all, its meshes included. T1
closes that. Everything else in the first case already draws.

## 2. Target

One tree. The `Document` holds scene nodes as nodes of their own kinds,
not as anchors of a second tree: a mesh node holds its geometry handle,
material and shading; a group, mesh, camera and light hold a local 3D
transform; the node's place in the tree is its place in the scene
graph. Hierarchy, the cascade, inheritance, events and `:hover` already
use that tree. The renderer derives GPU data from it: world matrices
in the transform table (4x4 entries since flat-scene F2), mesh
instances in `Retained`, as flat-scene F8 describes.

One pass. A scene is a context in the painter's list with a depth
range (flat-scene 1.3). 2D content at page level keeps paint order.
2D content given a place in a scene (a panel, F12) is depth-tested
against the scene's meshes, which is what "a 3D object partially
occludes a panel" means once the panel has a depth.

One hit test. The topmost visible thing at a point is the target:
kept hits in paint order at page level, the scene's ray inside a scene,
a panel's inverse matrix into its own kept hits (target-state 3.1).

Direct by default. Nothing is drawn into a texture and resampled
unless the author asks (`cache` on a panel, section 6) or the content
needs a layer (group opacity, filters).

## 3. Migration from the scene store

The store, the anchors and the `gpu-surface` hosting are public API
(`vapors-scene3d`, `<Scene scene= surface=>`), used by the racer,
one-scene and touché-independent demos. Each step below keeps them
working until the step that retires them, and each is a decision for
Tom before it is built.

| Step | Change | Keeps | Risk |
|---|---|---|---|
| M-a | Hits unified at page level (T1). No data moves | every API | low: a `pointer-events: none` surface gains a hit entry |
| M-b | The document owns node data: `Dom` gains typed scene-node setters (transform, geometry, material, shading) on scene tags; `scene3d-components` writes them instead of the store; the store becomes a view the document fills (`Scene` built from the tree each change, by dirty node) | `SceneRenderer`, the `gpu-surface` route, pixels | medium: two writers during the step; an assertion holds the store to the tree (one question, one answer) |
| M-c | The painter draws scene nodes from the tree in the one pass with depth (flat-scene F8). `<Scene>` no longer needs `scene=` and `surface=`; a `<Scene>` is an element with a box | `Item::Surface` for application renderers | high: `passes` per frame, MSAA, materials, the racer's 60 s run all move; F8's acceptance applies |
| M-d | The store's node tree is deleted; `Meshes` (geometry and material registry) stays | geometry and material handles | low once M-c holds |

Alternative to M-b: keep the store as the owner and make the anchors
thinner. That leaves two trees, which Tom has decided against
(roadmap, decision 1).

Retained GPU data: stays. Kept batches, the transform table and the
clip table are what make an edit write one entry; the one-pass scene
adds meshes to them, it does not replace them. What goes is the scene's
uniform slots (`scene3d-gpu/src/slots.rs`) and the surface backing
texture for scenes.

## 4. Slices

Each is the smallest change a person can see or measure, ordered so
the next is the most valuable one remaining after the last. T1 to T4
need no change to how a scene is drawn.

| # | Slice | A person gets | Accepted when | Cost to run |
|---|---|---|---|---|
| T1 | A surface with `pointer-events: none` passes the pointer to its scene's meshes, and elsewhere to what is painted below | A 3D object over a panel can be clicked where it is drawn, and the panel everywhere else | `crates/elements/tests/scene_hits_passing.rs`: mesh hit, fall-through to the element below, border, hidden surface, no watched scene, failing source, click paths, hover following a moving mesh both ways; existing `scene_hits*` unchanged | unit tier |
| T2 | The mixed page: a text field and an `<svg>` annotation, a `gpu-surface` over both with one opaque mesh crossing them, as a `.wisp` example with a script of fixed steps | The first mixed case on screen | At each step: the field's and the annotation's pixels are covered inside the mesh's silhouette and unchanged outside it (lavapipe, spot pixels and ink boxes as `one_scene.pixels`); `Document::hit` at points inside and outside the silhouette gives the mesh, the field, the annotation; typing in the half-covered field changes its text and its pixels outside the silhouette | gpu tier, one page |
| T3 | Incremental work pinned on that page | Evidence that moving the object does not repaint the page | Per step with the mesh moving: `elements_restyled`, layout and paint counts 0, `batches_written` 0, one surface render, one transform slot written. Per keystroke in the field with the mesh still: 0 surface renders, the field's batch written alone. Idle: 0 frames | unit and gpu tiers, counts only |
| T4 | Measures: GPU frame time (median, p95 from `GpuTimer`), resident GPU memory (a new sum of texture and buffer bytes alive: swapchain-size surface backing, depth, MSAA colour, atlas, retained buffers), release size of the mixed example and of hello (`ls -l` of the stripped binary and the web wasm, recorded with target, features and profile) | The baseline the one-pass work is judged against | Three scenes as the roadmap names them (static, UI-only motion, joint motion), numbers in `docs/perf/` with machine, viewport and revision; the memory sum checked against a hand count on one page | judged build; coordinated with the parity owner |
| T5 | M-b: scene node data in the document | One tree in fact; the store a derived view | Every scene test and pixel fixture unchanged; a debug assertion that the store equals the tree's nodes, proven by breaking; `bytes per element` for a mesh node recorded | unit and gpu tiers |
| T6 | M-c for the mixed page: the scene in the main pass with a depth attachment (flat-scene F8) | The 3D object drawn directly; one pass; no scene texture | T2's pixels and hits unchanged; `passes` per frame 1; T4's numbers taken again: the texture's bytes gone from the memory sum, GPU time compared | gpu tier, judged build |
| T7 | A panel with a place in the scene (flat-scene F12 restricted to a panel square to the camera at the 1:1 distance, so text stays snapped): depth-tested against meshes | Per-pixel occlusion between a mesh and a panel by depth, both ways (a mesh half behind, half in front) | A mesh intersecting the panel's plane is cut along the plane (pixel test); hits follow the depth boundary; the field still edits | gpu tier |
| T8 | Opt-in texture cache on a panel (`cache` attribute; target-state route T) | A static panel under an animating scene costs a textured quad | Same pixels within the paint rules at the cached resolution, same hits and focus; T4's numbers with and without; refused, naming the reason, when the view needs more texels than the cache holds | gpu tier, judged build |

T2 before T5: the mixed case is visible and tested on today's renderer
first, so T5 and T6 are refactors under fixed pixels, hits and counts.

## 5. Trade-offs

- **T1's rule against "a transparent scene pixel never takes the
  pointer".** T1 is opt-in through `pointer-events: none` on the
  surface, the same shape as an SVG container with `none` and a shape
  with `auto`. The alternative, always falling through where the scene
  answers no mesh, changes what existing pages do (the surface is the
  target today, tested and documented, and a surface may draw an
  opaque background the document cannot see). T1 changes nothing for a
  surface that takes the pointer.
- **Surface-first mixed case (T2 to T4) before the one pass (T6).**
  The 3D object is drawn through a texture the size of its surface
  until T6, so the first case is "HTML and SVG direct, 3D through a
  texture". It costs one extra pass and a swapchain-size texture when
  the surface covers the window; T4 puts numbers on both, and they are
  the case for or against T6's order.
- **Occlusion by paint order (until T7).** A whole scene is in front
  of or behind a page-level element; a mesh cannot be half behind a
  panel. The benchmark's first check (an object crossing in front) does
  not need more.
- **Hits by CPU ray, not a GPU id buffer.** The ray is exact for
  opaque triangles, costs no pass and no readback, and is what main
  has. A material that discards fragments would make the drawn
  silhouette differ from the triangles; materials may not discard
  before `material()` today (`flat-scene.md` F8).
- **Opt-in texture cache last.** It needs a layer mechanism main does
  not have (roadmap M2) and an equivalence test to be trusted; direct
  drawing needs neither.

## 6. T1 as built

- Paint: a visible `gpu-surface` whose `pointer-events` is `none`
  keeps its hit among the kept hits, with no cursor entry
  (`paint_own.rs`). An element that takes the pointer paints both, so
  `Painted::takes_pointer` reads the cursor map; no new per-slot field.
- Query: `KeptHits::held` gives every hit holding a point, last
  painted first, held in a debug build to a scan of every hit.
  `Document::hit` walks them: a hit that takes the pointer is the
  target, or its scene's anchor; a surface's that does not is the
  target only as the anchor its scene answers, else the walk goes on.
  `Painted::hit` (boxes only; scrolling starts there) passes over such
  a surface, and is one scan as before when the top hit takes the
  pointer.
- Guards: a hit painted with no cursor on anything but a `gpu-surface`
  panics naming the painter to fix (`events_hit.rs`); a debug build
  holds the first of `held` to the hit test's own answer. A passing
  surface removed since the last update is passed over; a removed
  element that takes the pointer ends the test with no target, as
  before.
- Cost: one hit entry per visible `pointer-events: none` surface; a
  hit test sorts the hits holding its point (the nesting depth at that
  point), where it took their maximum before. A surface that does not
  take the pointer and has a watched scene now has its scene asked on
  each hit test over it, and, while the pointer rests over it and a
  node of the scene moves, on each update (`hits_moved`), as a surface
  that takes the pointer already does. On main such a surface kept no
  hit and its scene was never asked. The racer's track is one: it
  inherits `none` from `body` (`crates/racer/ui/hud.wisp`). Where its
  scene's anchors inherit `none` too, every ask passes over every mesh
  and answers nothing (`crates/scene3d/src/pick.rs`). Not measured. If
  the racer's judged run shows it, the option is to not ask a scene
  whose own anchor computes `none`, at the price of a rule CSS does not
  have (a mesh with `auto` under such a scene would not be hit).
- Contract change, raised with the lead: `pointer-events: none` on a
  surface with a watched scene no longer hides the scene's meshes from
  the pointer when their anchors' own `pointer-events` is `auto`.
  Scene anchors are not the surface's descendants, so a page that sets
  `none` on a common ancestor (the racer's `html, body`) is unchanged.
