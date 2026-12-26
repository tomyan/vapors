//! The result of an update: what was painted, where each element is,
//! and which elements take the pointer, in painting order.

use crate::node_map::{NodeMap, NodeSet};

use vapors_dom::NodeId;
use vapors_scene::{Color, TextId};
use vapors_text::Layout;

use crate::canvas::CanvasFrom;
use crate::layout::BoxRect;
use crate::style::Cursor;

/// The canvas colour, the scene, the text runs it names, each element's
/// border box, and the elements a pointer can hit.
pub struct Painted {
    pub(crate) receipt: crate::hover_records::Receipt,
    /// This paint's revision and its damage since the one it replaced
    /// (`damage.rs`).
    pub(crate) damage: crate::damage::Damage,
    /// A debug build's record of every item as this paint draws it, the
    /// next repaint's "before" for `damage_check::assert_covered`.
    pub(crate) checked: Option<crate::damage_check::Snapshot>,
    /// The document's run-time shapes, shared, for the painter's store
    /// to take the slots that changed; set by each update.
    pub(crate) shapes:
        Option<std::rc::Rc<std::cell::RefCell<crate::document_shapes::DocumentShapes>>>,
    /// The document's deferred rows, shared, for a read of a node
    /// under one (`painted_rows.rs`); set by each update that defers.
    pub(crate) rows: Option<std::rc::Rc<std::cell::RefCell<crate::layout::row_defer::Rows>>>,
    pub(crate) canvas: Color,
    /// The element whose background became the canvas's, if one did.
    pub(crate) canvas_from: Option<CanvasFrom>,
    /// Device pixels per CSS pixel: the update's viewport scale.
    pub(crate) scale: f32,
    /// The texts, images, icons and surface names the scene's items
    /// name, by id (`slab.rs`).
    pub(crate) slabs: crate::slab::Slabs,
    /// Each element's border box, in its scroll frame (`frames.rs`).
    pub(crate) rects: NodeMap<BoxRect>,
    /// The scroll frame of each element with an entry in `rects`,
    /// `paddings`, `ranges` or `text_origins`, whose positions are in it.
    pub(crate) node_frames: NodeMap<usize>,
    /// Each scroll frame's shift and clip on the page.
    pub(crate) frames: crate::frames::Frames,
    /// Each element's padding box's top-left, for pointer offsets.
    pub(crate) paddings: NodeMap<[f32; 2]>,
    /// The regions standing at this paint, shared with the kept boxes:
    /// a member's place is read through its root's record
    /// (`painted_members.rs`). Released before the next layout and held
    /// again after every paint, kept or new (`update.rs`,
    /// `update_paint.rs`).
    pub(crate) regions: crate::painted::members::SharedRegions,
    /// The elements with a box and `visibility: visible` (focus, 3-E2a),
    /// but the members of a region whose root was left unpainted, which
    /// `is_visible` answers from the record (`painted_members.rs`).
    pub(crate) visible: NodeSet,
    /// Each part's hits in painting order, gathered from the scene view
    /// on the first hit test after paint order is walked, then patched
    /// by each update (`kept_hits.rs`).
    pub(crate) hits: std::cell::OnceCell<crate::kept_hits::KeptHits>,
    /// The hits this update removed or added, when known, for the
    /// hover after it (`events_hit.rs`).
    pub(crate) hits_changed: crate::kept_hits::HitsChanged,
    /// The cursor over each element that takes the pointer.
    pub(crate) cursors: NodeMap<Cursor>,
    /// Paint order, clips and which scroll containers a scroll over
    /// each element tries (`kept_order.rs`).
    pub(crate) order: crate::kept_order::KeptOrder,
    /// Each range input's track, for the pointer (3-E3a).
    pub(crate) ranges: NodeMap<crate::range_paint::Track>,
    /// Each text field's text origin, for the pointer (E6a), and the
    /// scroll frame it is in: its run's, the field's own when the field
    /// scrolls (entry 44), not the field's entries' frame.
    pub(crate) text_origins: NodeMap<([f32; 2], usize)>,
    /// What this was painted from (`kept_paint`).
    pub(crate) from: crate::kept_paint::PaintedFrom,
    /// Each slot's kept paint (`kept_box.rs`), walked in `order` for the
    /// scene and hits (`scene_view.rs`), kept in place for the next update.
    pub(crate) kept_boxes: crate::slot_list::SlotList<Option<crate::kept_box::KeptBox>>,
    /// The boxes left unpainted, which have no kept paint (`paint_skip.rs`).
    pub(crate) unpainted: crate::paint_skip_list::Unpainted,
    /// The slots a partial paint reads again, empty between updates: kept
    /// so that collecting them costs what they number (`slot_set.rs`).
    pub(crate) candidate_slots: crate::slot_set::SlotSet,
    /// The steps of `order` that draw, which the scene's items walk.
    pub(crate) drawn: crate::drawn_steps::DrawnSteps,
    /// Each scroll frame's drawing steps by their extents, which the
    /// kept batches find the steps in a view through.
    pub(crate) extents: crate::frame_extents::Extents,
    /// The last draw's batches and what they were made from.
    pub(crate) kept_batches: std::cell::RefCell<Option<crate::kept_batches::KeptBatches>>,
    /// Boxes painted by this update, for `UpdateCounts`.
    pub(crate) boxes_drawn: usize,
    /// Region members and runs drawn in their roots' parts.
    pub(crate) members_drawn: usize,
    /// Boxes this update shifted in place (`kept_shift.rs`), for `UpdateCounts`.
    pub(crate) boxes_shifted: usize,
    /// This update's splice was followed by patching the drawing steps,
    /// the extents index and the hits, not by making them afresh
    /// (`paint_partial_drawn.rs`), for `UpdateCounts`.
    pub(crate) splice_patched: bool,
    /// Kept parts this update read without painting (`paint_partial.rs`), for `UpdateCounts`.
    pub(crate) parts_visited_kept: usize,
    /// Scroll frames this update worked out (`paint_frames.rs`).
    pub(crate) frames_worked: usize,
    /// Each frame's clip chain links when this paint was measured
    /// (`clip_chain_frames.rs`).
    pub(crate) frame_chains: crate::clip_chain_frames::FrameChains,
    /// Scene items this update built, for `UpdateCounts`.
    pub(crate) items_built: usize,
    /// Elements whose `rects` and `paddings` entries this update put or
    /// removed (`kept_maps.rs`), for `UpdateCounts`.
    pub(crate) maps_patched: usize,
    /// What this update's patches did to `drawn` and `extents` (`blocks.rs`).
    pub(crate) index_counts: crate::blocks::IndexCounts,
    /// Each slot's stacking, for the next update's shape comparison (`changed_slots.rs`).
    pub(crate) stackings: crate::paint_order::Stackings,
}

impl Painted {
    /// The texts it shows, painted or placed unpainted: the count the
    /// text cache judges a shrink by.
    pub(crate) fn shown_texts(&self) -> usize {
        self.slabs.texts.live() + self.unpainted.texts()
    }

    /// Each per-slot list it keeps: name, length, capacity (the growth
    /// test, `slot_list_document_tests.rs`, reads these alone).
    #[cfg(test)]
    pub(crate) fn slot_lists(&self) -> Vec<(&'static str, usize, usize)> {
        let mut lists = vec![self.kept_boxes.named("kept_boxes")];
        lists.extend(self.from.placement.slot_lists());
        lists.extend(self.order.clips.slot_lists());
        lists.extend(self.order.tree.slot_lists());
        lists.extend(self.stackings.slot_lists());
        lists.extend(self.kept_hits().slot_lists());
        lists.extend(self.unpainted.slot_lists());
        lists
    }

    /// A paint of nothing on `canvas` at `scale`.
    pub(crate) fn empty(canvas: Color, canvas_from: Option<CanvasFrom>, scale: f32) -> Self {
        Self {
            receipt: crate::hover_records::Receipt::default(),
            damage: crate::damage::Damage::default(),
            checked: None,
            canvas,
            canvas_from,
            scale,
            slabs: crate::slab::Slabs::default(),
            rects: NodeMap::default(),
            node_frames: NodeMap::default(),
            frames: crate::frames::Frames::page(scale),
            paddings: NodeMap::default(),
            regions: crate::painted::members::SharedRegions::None,
            visible: NodeSet::default(),
            hits: std::cell::OnceCell::new(),
            hits_changed: crate::kept_hits::HitsChanged::Unknown,
            cursors: NodeMap::default(),
            order: crate::kept_order::KeptOrder::default(),
            ranges: NodeMap::default(),
            text_origins: NodeMap::default(),
            from: crate::kept_paint::PaintedFrom::default(),
            kept_boxes: crate::slot_list::SlotList::default(),
            unpainted: crate::paint_skip_list::Unpainted::default(),
            candidate_slots: crate::slot_set::SlotSet::default(),
            drawn: crate::drawn_steps::DrawnSteps::default(),
            extents: crate::frame_extents::Extents::default(),
            kept_batches: std::cell::RefCell::new(None),
            boxes_drawn: 0,
            members_drawn: 0,
            boxes_shifted: 0,
            splice_patched: false,
            parts_visited_kept: 0,
            items_built: 0,
            frames_worked: 0,
            frame_chains: Vec::new(),
            maps_patched: 0,
            index_counts: crate::blocks::IndexCounts::default(),
            stackings: crate::paint_order::Stackings::default(),
            shapes: None,
            rows: None,
        }
    }

    /// The colour under everything: what the window is cleared to.
    #[must_use]
    pub fn canvas(&self) -> Color {
        self.canvas
    }

    /// The element whose background is the canvas's, when the root or
    /// the body sets one; `None` when the canvas is the default white.
    #[must_use]
    pub fn canvas_from(&self) -> Option<CanvasFrom> {
        self.canvas_from
    }

    /// The update's viewport scale, device pixels per CSS pixel.
    #[must_use]
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// The display list: a view over the kept paint in paint order.
    #[must_use]
    pub fn scene(&self) -> crate::SceneView<'_> {
        let parts = (&self.kept_boxes[..], &self.frames);
        let steps = (&self.order.steps[..], &self.order.labels[..]);
        crate::SceneView::new(steps, &self.drawn, parts, &self.unpainted)
    }

    /// The text run a scene item names.
    ///
    /// # Panics
    /// When `id` is not one this update's scene names.
    #[must_use]
    pub fn text(&self, id: TextId) -> &std::rc::Rc<Layout> {
        resolved(self.slabs.texts.get(id.0), "text", id.0)
    }

    /// The image a scene item names.
    ///
    /// # Panics
    /// When `id` is not one this update's scene names.
    #[must_use]
    pub fn image(&self, id: vapors_scene::ImageId) -> &std::rc::Rc<vapors_scene::RgbaImage> {
        resolved(self.slabs.images.get(id.0), "image", id.0)
    }

    /// The document's number and each run-time shape slot changed
    /// since the store last took them, with its entry now (`None` when
    /// freed). They stay until [`Painted::shape_changes_taken`], so a
    /// take the store refuses loses none. A painter draws one document,
    /// so one store takes each change.
    ///
    /// # Panics
    /// On a `Painted` no update finished, which a document never hands
    /// out.
    #[must_use]
    pub fn shape_changes(&self) -> (u32, Vec<vapors_shapes::SlotChange>) {
        let shapes = self
            .shapes
            .as_ref()
            .expect("an update shares its shapes")
            .borrow();
        (shapes.cache.document(), shapes.cache.changes())
    }

    /// The store took [`Painted::shape_changes`]: they are forgotten.
    ///
    /// # Panics
    /// As [`Painted::shape_changes`].
    pub fn shape_changes_taken(&self) {
        let shapes = self.shapes.as_ref().expect("an update shares its shapes");
        shapes.borrow_mut().cache.clear_changes();
    }

    /// The icon a scene item names.
    ///
    /// # Panics
    /// When `id` is not one this update's scene names.
    #[must_use]
    pub fn icon(&self, id: vapors_scene::IconId) -> &std::rc::Rc<vapors_text::Icon> {
        resolved(self.slabs.icons.get(id.0), "icon", id.0)
    }

    /// The name of the surface a scene item names: its `gpu-surface`'s
    /// `name`, which the painter resolves to a mounted renderer.
    ///
    /// # Panics
    /// When `id` is not one this update's scene names.
    #[must_use]
    pub fn surface(&self, id: vapors_scene::SurfaceId) -> &str {
        resolved::<String>(self.slabs.surfaces.get(id.0), "surface", id.0)
    }

    /// The cursor over `point`: the one of the element it hits, the
    /// default arrow where it hits none. Boxes only: over a `gpu-surface`
    /// with a watched scene this is the surface's cursor, and
    /// `Document::cursor` gives the mesh's.
    #[must_use]
    pub fn cursor(&self, point: [f32; 2]) -> Cursor {
        self.hit(point)
            .and_then(|node| self.cursors.get(&node).copied())
            .unwrap_or(Cursor::Default)
    }

    /// The topmost element under `point` (CSS pixels) that takes the
    /// pointer: the last one painted whose border box holds it. A box
    /// holds its left and top edges, not its right and bottom. Boxes
    /// only: a watched scene's meshes are hit through `Document::hit`;
    /// scrolling starts here, at the box under the pointer.
    #[must_use]
    pub fn hit(&self, [x, y]: [f32; 2]) -> Option<NodeId> {
        let rounding = |slot| self.order.clips.rounding(slot);
        self.kept_hits().hit([x, y], &self.frames, &rounding)
    }

    /// The kept hits, gathered from the scene view when none are kept.
    pub(crate) fn kept_hits(&self) -> &crate::kept_hits::KeptHits {
        self.hits
            .get_or_init(|| crate::kept_hits::KeptHits::of(&self.scene()))
    }
}

/// The value an id names, or a panic naming the id.
fn resolved<'a, T>(value: Option<&'a T>, kind: &str, id: u32) -> &'a T {
    value.unwrap_or_else(|| {
        panic!(
            "{kind} id {id} is free or was never issued (painted.rs, slab.rs); `cargo xtask test`"
        )
    })
}

#[path = "painted_members.rs"]
pub(crate) mod members;
#[path = "painted_rows.rs"]
mod rows;
