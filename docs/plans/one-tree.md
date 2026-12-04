# One document tree for HTML, SVG and 3D: thin slices

Status: plan, 2026-11-29 (lead entry 157). Read from `origin/main` at
`c08dd99c`. Every slice is a proposal. T1 was built one way and that
way was decided against (section 6); the branch that adds this file
pins the behaviour that is kept. Section 6 holds the one measurement
taken; each slice names what it measures.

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
`pointer-events: none` is not hit at all, its meshes included. T1 is
to close that, and how is open (section 6). Everything else in the
first case already draws.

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
| M-a | Hits unified at page level (T1). No data moves | every API | depends on the route chosen for T1 (section 6) |
| M-b | The document owns node data: `Dom` gains typed scene-node setters (transform, geometry, material, shading) on scene tags; `scene3d-components` writes them instead of the store; the store becomes a view the document fills (`Scene` built from the tree each change, by dirty node) | `SceneRenderer`, the `gpu-surface` route, pixels | medium: two writers during the step; an assertion holds the store to the tree (one question, one answer) |
| M-c | The painter draws scene nodes from the tree in the one pass with depth (flat-scene F8). `<Scene>` no longer needs `scene=` and `surface=`; a `<Scene>` is an element with a box | `Item::Surface` for application renderers | high: `passes` per frame, MSAA, materials, the racer's 60 s run all move; F8's acceptance applies |
| M-d | The store's node tree is deleted; `Meshes` (geometry and material registry) stays | geometry and material handles | low once M-c holds |

M-b is to be reached by D1 to D3 (section 7), one kind of node data
moved at a time through per-node sinks, in place of a store built from
the tree.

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
| T1 | A surface lying over a panel gives the pointer to its scene's meshes where they are drawn, and elsewhere to what is painted below. Not through `pointer-events: none` on the surface, which keeps passing the pointer through the whole scene (section 6); the route is open | A 3D object over a panel can be clicked where it is drawn, and the panel everywhere else | Mesh hit, fall-through to the element below, border, hidden surface, no watched scene, failing source, click paths, hover following a moving mesh both ways; existing `scene_hits*` and `scene_hits_passing.rs` unchanged | unit tier |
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

- **T1's routes.** Section 6 lists them. Each either changes what an
  existing page does or adds something an author must write.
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

## 6. T1: what was decided, and what is open

Built first and decided against (Tom, 2026-11-29, Q31): a surface with
`pointer-events: none` and a watched scene had its scene asked, and a
mesh whose anchor's own `pointer-events` is `auto` was the target
where the scene answered it. It changed what `none` on a surface does
today, so it is not taken.

Kept, and pinned by `crates/elements/tests/scene_hits_passing.rs`: with
`pointer-events: none` on a surface the pointer passes through the
whole surface to what is painted below it. A scene watched on it is
not asked, by a hit test, a move, a press or `hits_moved`, so a mesh
with `auto` is not hit, hovered or pressed, and a failing source
refuses no update.

Measured on that first build, for whichever route is chosen (racer,
release, `Racer::new()` laid out at 1100x720, no frames drawn, pointer
moves alternating between two points over the track, Intel Core
i5-10500T, median of 5 runs): asking a scene that answers no mesh cost
about 2.3 µs an ask, and the event route hit-tests the point three
times a move, so a move went from 1.43 µs to 8.26 µs. A route that
asks a scene on a surface the racer's track would match has that cost
on the racer.

Routes for T1, none built, each a decision for Tom:

| Route | An author writes | Existing pages |
|---|---|---|
| A surface that takes the pointer passes it below where its scene answers no mesh | nothing | change: the surface is the target there today (`scene_hits::where_the_scene_answers_nothing_the_surface_is_the_target`), and a surface may draw an opaque background the document cannot see |
| An attribute on the surface that asks for that (a name is to be chosen) | the attribute | unchanged |
| Wait for the scene in the one pass (T6, flat-scene F8), where a mesh is a painted item with its own hit | nothing | unchanged until M-c; the first mixed case (T2) then has the object drawn over the panel and not hit |

T2 can go ahead of the choice with `pointer-events: none` on its
surface: the field and the annotation then take the pointer everywhere,
inside the object's silhouette too, and the mesh's hit is added to
T2's checks once a route is taken.

## 7. D1: the document holds a scene node's local transform

Built on `scene/e157-d1-document-transform`, from the direct-path
assessment of 2026-11-29 and its independent review (entry 157). Each
choice below is the option that assessment recommended.

A node component (`<Group>`, `<Mesh>`, `<Camera>`, `<Light>`) sets each
value of its `transform` signal on its anchor with
`Dom::set_scene_transform`. The document holds the value
(`crates/elements/src/scene_transforms.rs`) and, when its bits differ
from the held one, calls the anchor's sink before the set returns. The
sink, registered by `Dom::watch_scene_transform` at mount before the
effect is made (`crates/scene3d-components/src/transform.rs`), is the
only writer of the mounted node's transform in the store after mount:
it invalidates the surface and calls `Scene::set_transform`. At mount the
store's `add` is given the signal's first value, which the sink then
writes again. A node the
application adds to its own `Scene` has no anchor and stays the
application's to write. Existence and parentage stay with the store and
`placement.rs` until D2.

- Both `Dom` methods are required; the recording `Dom` records them.
- The value is the scene's `Transform` from `vapors-scene3d-model`
  (action 67, after D3's first slice). D1 first used `SceneTransform`, a
  mirror of plain arrays in `vapors-dom` that the sink converted with
  `Transform::new`; until the watch the document held it unchecked. A
  `Transform` is checked when it is made, so the document holds no
  non-finite field, zero scale or rotation that is not unit. The
  document compares by bits in a private function in
  `scene_transforms.rs`. `vapors-dom` may not depend on naga, wgpu or
  `vapors-scene3d` (`[layers.forbid]`).
- Refused, naming the element: a set or watch on any tag but `group`,
  `mesh`, `camera`, `light`; a second watch. A set on a removed anchor
  panics in the arena, as every other `Dom` call does.
- A value set before the watch is kept and given to the watch once.
- A set marks no update due. When the pointer is over the anchor's
  watched scene, the hover is tested again at the next update
  (`hits_moved_within`); `SceneHits` no longer holds the document.
- A sink's `Err` (a stale scene node, a scene already borrowed, a closed
  surface) is kept on the anchor once and fails every update, naming
  the component, while the anchor is in the tree, as any refusal kept
  on an element does; a later successful write does not clear it. The
  document then holds no value, so an equal set tries again.
- Writes are counted across updates: `Document::take_scene_transform_writes`.
- A removed subtree is walked once for every scene map
  (`scene_removed.rs`), and not at all while the maps are empty
  (`Document::take_scene_map_visits`).

Held by `crates/elements/tests/scene_transform*`,
`crates/scene3d-components/tests/scene_transforms.rs` and
`scene_transform_borrows.rs`, and
`crates/racer/src/app/world_writes_tests.rs`. Bounds: one of 100 meshes
moved with the pointer away is 1 write, no update due, 1 world
recomputed (B1); under the pointer, the update tests the hover once
and restyles, lays out and checks nothing beside 100 or 1000 rows (B2);
a frame of driving the racer is 2 writes (car and camera) and a paused
frame 0 (B3); an equal set is 0 writes (B4); a group of 4 meshes moved
is 1 write and 5 worlds (B5); a 999-row list removed beside a scene
visits 1000 nodes, and 0 on a page with no scene (B6). The test-only
`assert_store_follows` holds each anchored node's store transform to
the document's after each step of the tests in `scene_transforms.rs`
and the handler test in `scene_transform_borrows.rs`; the scene
component tests from before D1 (`scene_components.rs`, `scene_rows.rs`,
`keyed_anchors.rs` and the rest) do not call it.

Not measured: the racer's CPU per frame with D1 (the assessment's 1%
refutation), which needs a judged run coordinated with the parity
owner.

| # | Next | Retires |
|---|---|---|
| D2 | The document reports a scene element's insert, removal and move to its scene's sink; the store's `add`, `remove` and `reparent` are called only from there | `placement.rs`'s table, `data-scene3d-node`, `remove_on_cleanup` |
| D3 | Geometry handle, material and shading held by the mesh element | the component's direct `set_material`, `set_shading` |
| D4 | M-c (flat-scene F8): the painter draws mesh elements in the one pass; the store's node tree is deleted. T3 and T4 baselines first | the store's nodes, the scene texture |

D3 needs the document to hold typed scene data, and `vapors-dom` is not
to depend on `vapors-scene3d`, which builds naga for the material check.
Tom chose (Q40, 2026-12-03) to split the value types into a glam-only
crate that `vapors-dom` can depend on, over the alternatives: plain
mirror types in `vapors-dom` (as D1's `SceneTransform` was) that the
component converts, `vapors-dom` depending on `vapors-scene3d` and so on
naga, or an untyped `Rc<dyn Any>` per anchor. Its first slice,
entry 213, moves the value types into `vapors-scene3d-model`, which
depends on glam alone: `Colour`, `Transform`, `View`, `Projection` with
`project` and `view_projection`, `SceneError`, `Shading`, `Light`,
`Ambient`, `MAX_LIGHTS` and `CameraHandle`. `vapors-scene3d` re-exports
each at its old path, so its public API is unchanged. `GeometryHandle`,
`Geometry`, `GeometryId`, `MaterialId` and `NodeId` stay in
`vapors-scene3d`, which builds them through crate-private paths. Rust has
no friend crates, so moving them would add public constructors.
`GeometryHandle` and `MaterialId` would be decided at D3's mesh slice,
and `NodeId` would not need to move, since D3 would not name store nodes. The
next slice would let the mesh element hold its geometry handle, material
and shading, as the row above says.
