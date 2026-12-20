//! What the last update did, counted: the cache misses the incremental
//! tests hold (restyled, laid out, text built) and the structural work
//! of each phase.

use crate::damage::DamageDecline;
use crate::edit_decline::EditDecline;
use crate::lane_decline::LaneDecline;
use crate::splice_decline::SpliceDecline;

/// Structural counts of the work the last [`Document::update`] did, for
/// diagnostics and tests: units of work, not time. Every count resets
/// to 0 when an update starts and each phase sets its own as it runs,
/// so a refused update reports the phases it ran and 0 for those after
/// the refusal; before the first update, all are 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct UpdateCounts {
    /// Nodes whose tags, attributes, text and listeners the style phase
    /// checked again before restyling: those marked or added since the
    /// last update, each once; every node on the first update. A parent
    /// whose children changed is one of them; each check reads its node
    /// alone (`check_node` gives it no arena), so an insert checks the
    /// same nodes at any size (`insert_checks_rows.rs`) and each for
    /// the same work.
    pub nodes_checked: usize,
    /// Nodes the style phase gathered from the subtrees added since the
    /// last update, before those also marked were merged (`style_checks.rs`,
    /// `added_subtrees`); 0 when it checks every node. Each insert
    /// records its child as added, so a subtree built node by node
    /// records every node in it.
    pub added_nodes_gathered: usize,
    /// Elements the style phase checked again after restyling: those
    /// restyled, marked or added since the last update, and the svgs
    /// holding a shape among them; every element on the first update.
    pub elements_visited: usize,
    /// Elements the style phase restyled; 0 when the restyle failed (the
    /// partial count of a failed restyle is not kept).
    pub elements_restyled: usize,
    /// Restyled elements that took a computed style from the share
    /// table: keyed (`Dom::create_keyed_element`), their key shareable,
    /// and an element with the same share key restyled before them
    /// (`restyle_share.rs`). This and the next three are 0 when the
    /// restyle failed, as `elements_restyled` is.
    pub styles_shared: usize,
    /// Restyled keyed, shareable elements whose style was computed and
    /// put in the share table: one per distinct share key restyled.
    pub styles_computed: usize,
    /// Restyled elements created without a key (hand-built pages, the
    /// root and body), styled each for itself as before sharing.
    pub styles_unkeyed: usize,
    /// Restyled keyed elements whose key cannot share: a rule any of
    /// its elements can match reads siblings or descendants, or sits
    /// under `@container`.
    pub styles_unshareable: usize,
    /// Restyled keyed elements whose style was computed from their
    /// key's compiled winners (`restyle_compiled`); 0 when the restyle
    /// failed, as the counts above.
    pub winners_compiled: usize,
    /// Restyled elements of a hand-written key (`Winners::Unanalysed`),
    /// computed by the full cascade: generated code that stops emitting
    /// winners shows here.
    pub winners_runtime: usize,
    /// Restyled elements of a component tag's key
    /// (`Winners::ComponentTag`), computed by the full cascade.
    pub winners_component_tag: usize,
    /// Of `winners_compiled`, those another crate's sheet reaches,
    /// whose rules were matched on the element as well.
    pub winners_foreign: usize,
    /// Computed style allocations alive after the update: the share
    /// table's entries and every element styled for itself.
    pub styles_live: usize,
    /// Restyled elements that took a used style from the used-style
    /// table: their computed style came from the share table, and an
    /// element with the same computed style, parent used style and
    /// place (`style/used_share.rs`) was restyled before them. This and
    /// the next are 0 when the restyle failed.
    pub used_shared: usize,
    /// Restyled elements whose used style was derived: one per distinct
    /// entry of the used-style table, and every element whose computed
    /// style is its own or whose used style is refused. An element
    /// vapors does not implement (`check::implemented`) has no used
    /// style and is counted in neither, so the two can add up to less
    /// than `elements_restyled`.
    pub used_derived: usize,
    /// Layout boxes built from the styled tree: one per element that
    /// is neither `display: none` nor inline (the root, block-level and
    /// replaced elements, and an `svg` as one box with none for its
    /// children), and one per text run. A `display: none` element's
    /// subtree and inline elements, whose text is part of a run, have
    /// none.
    pub boxes_built: usize,
    /// Elements whose box children an insert or remove edited in place
    /// (`layout/child_edits.rs`): the inserted children built and put
    /// in after their previous sibling's box, the removed taken out,
    /// no other child built or walked in the DOM. The edit still copies
    /// and searches the box's child list, O(children).
    pub children_edited: usize,
    /// Elements whose inserts and removes were not made as an edit:
    /// built shallow instead, or, making no box of their own, built by
    /// an ancestor (`EditDecline::OwnerHasNoBox`).
    pub children_edits_declined: usize,
    /// The condition that declined the first of those (the owners by
    /// slot, then the elements with no box), when
    /// `children_edits_declined` is above 0, else `None`.
    pub children_edit_decline: Option<EditDecline>,
    /// Times Taffy asked a box for its layout, a cache hit included. A
    /// box can be asked more than once in an update (measured, then
    /// laid out), and a box under a cache hit is not asked at all.
    pub layout_calls: usize,
    /// Times Taffy laid a box out rather than reading its cache.
    pub boxes_laid_out: usize,
    /// Times a block container was laid out by its lane
    /// (`layout/lane_layout.rs`, `docs/plans/splice-layout.md`): its
    /// children put in or changed since laid out and their starts
    /// summed in the lane's tree, the rest neither asked nor placed by
    /// the lane.
    pub lanes: usize,
    /// Times a block or flex container was laid out by Taffy because its style, place or a child
    /// kept it out of a lane. One `layout/lane_lone.rs` skips counts neither here nor in `lanes`.
    pub lanes_declined: usize,
    /// The condition that declined the first of those, when
    /// `lanes_declined` is above 0, else `None`.
    pub lane_decline: Option<LaneDecline>,
    /// Times a lane asked one of its children for its layout and had
    /// its answer, a child answering from its cache included: a lane
    /// filled for a size query and again for the layout asks each child
    /// twice. A child the lane cannot lay out is not counted, though
    /// the children before it are, and Taffy then lays the container
    /// out.
    pub lane_children_asked: usize,
    /// Lane containers whose children are frames of their own after this
    /// update (`docs/plans/splice-layout.md`, section 11): those placed
    /// framed and those kept framed.
    pub lanes_framed: usize,
    /// Lane containers placed this update whose children could not be
    /// frames of their own (`LaneFramePixel`, `LaneFrameScrollingChild`): their
    /// children keep the placement from before lane frames
    /// (`docs/plans/splice-layout.md`, section 11).
    pub lanes_unframed: usize,
    /// The reason for the first of those, when `lanes_unframed` is above
    /// 0, else `None`.
    pub lane_unframed: Option<LaneDecline>,
    /// Rebuilt boxes whose subtree changed and that layout laid out in
    /// isolation (`layout/isolated.rs`): asked what their parent asked
    /// the box they replaced, they answered the same, so their
    /// ancestors kept their cached layouts.
    pub owners_isolated: usize,
    /// Rebuilt boxes whose subtree changed and that answered otherwise
    /// (a size, margin or baseline changed, or an out-of-flow box
    /// bubbles up), or whose style or natural size changed: their
    /// ancestors were laid out again.
    pub owners_resized: usize,
    /// Rebuilt boxes whose subtree changed with nothing to compare
    /// against: no box held the slot, it was never asked, the old
    /// cache lost a layout's input, its size answer bubbled an
    /// out-of-flow box up or was disowned, it was asked more ways
    /// than it records, it is absolute or fixed, it is restyled with
    /// a calc, it is the root or it is a text box (see
    /// `layout/isolated.rs`). Their ancestors were laid out again.
    pub owners_uncompared: usize,
    /// Recorded size answers disowned this update: a box answered a
    /// size query otherwise than its record, which cannot happen
    /// unless something under it changed without its cache being
    /// cleared; the record is dropped so the box is not compared
    /// (`layout/tree_cache.rs`). 0 on every update today.
    pub size_answers_disowned: usize,
    /// Boxes whose rect layout worked out again (IU3 3b): those Taffy
    /// laid out or gave a new layout, those built again or scrolled,
    /// the boxes above them, and the boxes placed in a box whose
    /// content moved. Every box when nothing is kept.
    pub boxes_placed: usize,
    /// Boxes not built again whose rect or padding changed since the
    /// last paint; 0 when nothing is kept.
    pub boxes_moved: usize,
    /// Boxes the narrowed rebuild's lending visited, comparing each
    /// rebuilt box with the box taken from its slot (`Lender::lend_from`);
    /// 0 when every box was built.
    pub boxes_lend_visited: usize,
    /// Boxes the narrowed rebuild moved out to read again: every box it
    /// rebuilds but the vacated (`layout/slots_vacate.rs`).
    pub boxes_taken: usize,
    /// Boxes of removed children whose nodes were freed, dropped in
    /// their slots unmoved (`layout/slots_vacate.rs`).
    pub boxes_vacated: usize,
    /// Child entries the narrowed rebuild searched or compared one by one:
    /// where an owner's lane holds every child, its edits are found
    /// through it in O(log n) and none is counted (4h).
    pub children_scanned: usize,
    /// Scroll containers whose range the placement walk measured from
    /// their content (4g): those laid out or built again; a container
    /// that only scrolled is clamped to the range it kept.
    pub scroll_ranges_measured: usize,
    /// In-flow children chained to the slot they are placed in before
    /// the placement walk (M10b, `placement.rs`): those of each slot
    /// built again or laid out, each such slot once. 0 when nothing is
    /// kept, as the walk chains every slot then.
    pub slots_chained: usize,
    /// Boxes marked kept for the next update (`KeptBoxes::keep`): those
    /// built this update; every other box was kept already.
    pub boxes_kept: usize,
    /// Slots whose stacking (`stacking.rs`) was made from their style:
    /// those built again (IU3 kept stackings); every held slot when
    /// nothing is kept.
    pub stackings_computed: usize,
    /// Boxes paint drew: one per box in painting order, outlines and
    /// scroll thumbs not included. A box built again, or cut by
    /// another clip, is drawn, as is a moved box whose kept paint
    /// cannot be shifted exactly; the others' kept paint stays in place
    /// (`kept_box.rs`), and none is drawn when the update showed the
    /// last update's paint (`kept_paint.rs`).
    pub boxes_painted: usize,
    /// Boxes that moved or were cut by another clip whose kept paint
    /// was shifted in place of being drawn (IU3 3c-3e,
    /// `kept_shift.rs`): the box kept its size and padding and lies on
    /// whole device pixels before and after, its edges snapping as
    /// they did, moved.
    pub boxes_shifted: usize,
    /// Scroll frames this update worked out (`paint_frames.rs`): every
    /// one when they were made afresh, else those whose container
    /// scrolled or whose clips were redone and the frames nested in them,
    /// stopping at a frame kept by its own part (`frames_relative.rs`).
    pub scroll_frames_worked: usize,
    /// Boxes whose kept paint paint read and kept rather than drew:
    /// those moved or whose clip was worked out again, but whose paint
    /// was made from the same rect, clip and padding (IU3 3c-3d2). The
    /// kept paint of every other box is neither read nor copied.
    pub parts_visited_kept: usize,
    /// Scene items (paint records) paint built: those of the boxes it
    /// drew, their outlines, and every scroll thumb; kept items are
    /// not counted.
    pub scene_items_built: usize,
    /// Elements whose entries in the border and padding box maps paint
    /// replaced or removed: those built again, moved or gone since the
    /// last paint (IU3 3c-3b); every element when paint built the maps
    /// afresh, and none when the update showed the last update's paint.
    pub map_entries_patched: usize,
    /// Entries of paint's two ordered indexes, the drawing steps and
    /// the scroll frames' extents, that this update's patches moved,
    /// a block pointer moved when a block splits or empties counting
    /// as one: each index is kept in blocks of [`Self::INDEX_BLOCK`]
    /// entries (`blocks.rs`), so a step that starts or stops drawing
    /// moves at most a block's entries in each, plus the block
    /// pointers after a split or an emptied block, whatever the page's
    /// size. An index made afresh, whole or by frame (below), counts 0.
    pub index_entries_moved: usize,
    /// 1 when a patch of more steps than `REBUILD` made the extents index afresh,
    /// O(drawing steps): their frames held over half its entries, or slots changed.
    pub index_rebuilds: usize,
    /// The frames such a patch made again or dropped instead (`frame_extents_touched.rs`).
    pub index_frames_rebuilt: usize,
    /// 1 when a splice patched too many slots, so the indexes were made afresh
    /// (`paint_partial_drawn.rs` `many`); `order_walks` 1 makes them afresh too.
    pub index_afresh_many: usize,
    /// Blocks the two indexes hold after the update, which bound the
    /// block pointers one patch can move.
    pub index_blocks: usize,
    /// Times paint order (the paint steps, with each thumb's place)
    /// was walked over the whole tree: 1 when the tree's shape changed
    /// since the last paint (a box added, removed or moved among its
    /// siblings, or its stacking changed), else 0 (IU3 3c-3c).
    pub order_walks: usize,
    /// Times the scroll chains were walked over the whole tree: 1 when
    /// the shape changed, else 0.
    pub chain_walks: usize,
    /// Times the kept paint order, clip tree, clips and chains were
    /// spliced for inserted and removed in-flow boxes in place of being
    /// walked (`order_splice.rs`, `docs/plans/splice.md` (c)): 1 or 0.
    pub order_splices: usize,
    /// Of those, the splices whose drawing steps, extents index and hits
    /// were patched by the splice's edits, not made afresh
    /// (`paint_partial_drawn.rs` `many`): 1 or 0.
    pub order_splices_patched: usize,
    /// Times a shape change could not be spliced and the whole tree was
    /// walked instead: a changed slot's children reordered, a box with
    /// a stacking other than the default inserted or removed, or a
    /// rebuilt box's stacking changed; 1 or 0.
    pub splices_declined: usize,
    /// The condition that declined the splice when `splices_declined`
    /// is 1, else `None`.
    pub splice_decline: Option<SpliceDecline>,
    /// The rects of the paint's damage since the paint it replaced
    /// (`Painted::damage_since`), 0 when declined or kept whole.
    pub damage_rects: usize,
    /// Why the paint's damage is unknown, `None` when it is known.
    pub damage_decline: Option<DamageDecline>,
    /// Paint-order labels the splice relabelled to make room for the
    /// steps it put in (`paint_labels.rs`), every label when it found no
    /// range with room: each relabelled step's entries are patched.
    pub paint_relabelled: usize,
    /// Times the splice relabelled every label (counted in
    /// `paint_relabelled` too), so a page that hits it shows.
    pub paint_relabel_all: usize,
    /// 1 when the update left the kept batches' steps to be sorted again
    /// at the next draw, every frame searched afresh: a frame moved, paint
    /// order was walked, every label relabelled, or the patch at a lane's
    /// ends fell back (`KeptBatches::lanes_moved`); else 0. Insert and
    /// `FlexInsert` take the patch when this stays 0.
    pub batch_steps_sorted_again: usize,
    /// Boxes whose clip paint worked out again: those built again or
    /// moved, and below them those whose clip comes from a box whose
    /// clip changed; every slot when the shape changed.
    pub clips_redone: usize,
    /// Times the update hit tested the pointer's position after paint
    /// (`events_hit.rs`): 1 when a hit paint removed or added holds the
    /// pointer or is the hovered element's, or the hits were gathered
    /// afresh or not gathered since the last update; else 0, and the
    /// hover stands, as it does while an element holds the mouse
    /// capture (M11).
    pub hovers_tested: usize,
    /// Paths the document's shape cache tessellated: each distinct
    /// path a `<path>` paints, once for the scale it is drawn at (one
    /// -scene S4a); 0 on an update that paints no new path.
    pub shapes_tessellated: usize,
    /// The run-time shapes live after the update (one or more elements
    /// paint each), and the slots the cache holds: live ones and free
    /// ones for reuse. Both stay flat while elements come and go.
    pub shapes_live: usize,
    /// See [`UpdateCounts::shapes_live`].
    pub shape_slots: usize,
}
