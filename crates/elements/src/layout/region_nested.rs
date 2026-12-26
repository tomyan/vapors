//! The first region evaluator (E559 P2, a1): a region's members' boxes
//! built into a reused scratch list and laid out by a nested box tree,
//! so block, flex and lane arithmetic is layout's own; the root's answer
//! returned, each member's place kept as a record, the boxes dropped.

use taffy::{BlockContext, LayoutInput, LayoutOutput, NodeId as TaffyId, RunMode};
use vapors_dom::NodeId;

use super::content::{Entry, RegionContent, RunRecord};
use super::{Member, RegionRecord};
use crate::layout::boxes::{Source, build_members};
use crate::layout::build_scratch::BuildScratch;
use crate::layout::layout_box::{Content, LayoutBox};
use crate::layout::region_eval::{RegionEval, RegionShared};
use crate::layout::tree::BoxTree;
use crate::node_map::NodeMap;

/// What the evaluator did: the scratch cost a region costs (E601 condition 2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct NestedCounts {
    /// Region layouts asked of it (cache misses of a root).
    pub(crate) evaluations: usize,
    /// Boxes built into the scratch list, summed over evaluations.
    pub(crate) boxes_visited: usize,
    /// Times the scratch list's storage grew.
    pub(crate) allocations: usize,
    /// Member walks: roots compared in full, their fingerprints alike.
    pub(crate) member_walks: usize,
    /// Records copied from an alike root's, members mapped by position,
    /// in place of an evaluation (E606-RU, `region_reuse.rs`).
    pub(crate) copies: usize,
    /// Kept records `keep_regions` checked for a root no longer standing
    /// as a region (`region_held.rs` `regions_gone`).
    pub(crate) standing_checks: usize,
    /// Times the kept regions were copied, being shared with the last
    /// paint when this layout changed them (`region_held.rs`).
    pub(crate) snapshot_clones: usize,
    /// Members built by the evaluator: an ask with no build held.
    pub(crate) member_builds: usize,
    /// Asks served by the guard's member build (`region_nested_keep.rs`).
    pub(crate) guard_builds_used: usize,
    /// Most roots holding boxes at once, guard builds or kept trees.
    pub(crate) held_roots_peak: usize,
    /// Most bytes those boxes' storage held at once.
    pub(crate) held_bytes_peak: usize,
    /// Region roots compared with an earlier root found by the lookup
    /// (`region_nested_reuse.rs`), reuse on.
    pub(crate) comparisons: usize,
    /// Subtrees looked up for alike answers within nested trees.
    pub(crate) nested_lookups: usize,
    /// Lanes laid out in nested trees, summed over evaluations.
    pub(crate) nested_lanes: usize,
    /// Guard builds dropped when their root's copy was noted.
    pub(crate) dropped_at_copy: usize,
    /// Builds and trees dropped at the end of the layout, never asked
    /// for a final layout (a root that took a copy, for one).
    pub(crate) kept_dropped_unasked: usize,
    /// Asks the row program answered with no nested tree (`region_row.rs`).
    pub(crate) programs: usize,
    /// Of those, the asks answered from a root's kept shape, no member
    /// box built (`region_nested_row.rs`).
    pub(crate) unbuilt: usize,
    /// Asks it left to the nested tree: the root is not a row in its form.
    pub(crate) left_form: usize,
    /// Asks it left to the nested tree: a row in its form, asked a way
    /// it does not answer.
    pub(crate) left_ask: usize,
    /// Roots admitted as repeats of an earlier root of the same build,
    /// with no guard build (`region_repeat.rs`).
    pub(crate) repeats: usize,
    /// Boxes of members and their texts the build guard built, taken
    /// by this layout: built outside the main tree, so not in
    /// `UpdateCounts::boxes_built` (`region_nested_keep.rs`).
    pub(crate) guard_member_boxes: usize,
    /// Members and runs the row program wrote into records: placed
    /// there, not by the placement walk, so not in
    /// `UpdateCounts::boxes_placed` (`region_nested_row.rs`).
    pub(crate) row_members_recorded: usize,
    /// Items the row program sized when it read a root's shape: a text
    /// measured or a fixed size read, once a shape. The members' layout
    /// work under the program: its answers after that are arithmetic,
    /// and no member box is asked for a layout, so none is in
    /// `UpdateCounts::layout_calls` (`region_nested_row.rs`).
    pub(crate) row_items_sized: usize,
    /// The members and runs of the records dropped because their root's
    /// box is no longer a region root's (`region_held.rs` `keep_regions`).
    pub(crate) members_forgotten: usize,
}

/// Lays regions out with a nested box tree over a scratch build.
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent switches of one evaluator: reuse, keep and programs are off in the debug check's fresh layout or in a test, fingerprints_collide is a test's"
)]
pub(crate) struct NestedBoxes<'s> {
    source: &'s Source<'s>,
    scratch: BuildScratch,
    /// The records of the roots laid out in a layout run.
    pub(crate) records: NodeMap<RegionRecord>,
    /// Their runs and paint order.
    pub(crate) contents: NodeMap<RegionContent>,
    pub(crate) counts: NestedCounts,
    /// Whether an alike root may take a copy of a record (E606-RU).
    pub(crate) reuse: bool,
    /// Each root that took an alike root's answers, with that root.
    copies: Vec<(NodeId, (NodeId, usize))>,
    /// The copies whose source this layout did not lay out, in the order
    /// they were copied, for `keep_regions` (`region_reuse.rs`).
    pub(crate) owed: Vec<super::reuse::OwedCopy>,
    /// Each region root's fingerprint this layout (`region_reuse.rs`).
    fingerprints: rustc_hash::FxHashMap<NodeId, u64>,
    /// Whether a root's boxes are held between its asks (E606-W7); not
    /// in the debug check's fresh layout, which builds every ask.
    pub(crate) keep: bool,
    /// Every fingerprint the same: a forced collision (test only).
    pub(crate) fingerprints_collide: bool,
    /// Whether the row program answers the roots in its form; not in the
    /// debug check's fresh layout, whose nested trees it is compared with.
    pub(crate) programs: bool,
    /// The shape of each root the row program read, kept from update to
    /// update (`KeptBoxes::region_rows`) until the root's box is built
    /// again, takes a copy or stops standing.
    pub(crate) rows: NodeMap<super::row::Shape>,
    held: keep_part::HeldRoots,
    /// Each node-free root's last layout run, its inputs and answer,
    /// kept across updates as `rows` are (`KeptBoxes::node_free_runs`):
    /// a root asked the same again answers the same, its standing record
    /// entered by that run (E712 proof mode).
    pub(crate) node_free_runs: NodeMap<(LayoutInput, LayoutOutput)>,
}

impl<'s> NestedBoxes<'s> {
    pub(crate) fn new(source: &'s Source<'s>) -> Self {
        Self {
            source,
            scratch: BuildScratch::new(),
            records: NodeMap::default(),
            contents: NodeMap::default(),
            counts: NestedCounts::default(),
            reuse: true,
            copies: Vec::new(),
            owed: Vec::new(),
            fingerprints: rustc_hash::FxHashMap::default(),
            keep: true,
            fingerprints_collide: false,
            node_free_runs: NodeMap::default(),
            programs: true,
            rows: NodeMap::default(),
            held: keep_part::HeldRoots::default(),
        }
    }

    /// The members' boxes built into the scratch list, counted.
    fn built(&mut self, root: NodeId) -> Vec<LayoutBox> {
        let capacity = self.scratch.boxes.capacity();
        build_members(self.source, root, &mut self.scratch);
        if self.scratch.boxes.capacity() > capacity {
            self.counts.allocations += 1;
        }
        self.counts.member_builds += 1;
        self.counts.boxes_visited += self.scratch.boxes.len();
        std::mem::take(&mut self.scratch.boxes)
    }

    /// Takes `boxes` back as the scratch list's storage, emptied.
    fn release(&mut self, mut boxes: Vec<LayoutBox>) {
        boxes.clear();
        self.scratch.boxes = boxes;
    }

    /// Each element box's member record and each text box's run, in
    /// tree order; the root's box is in `root_slot` in the kept tree. The
    /// runs are moved out of the nested boxes, which are dropped.
    fn record(
        &self,
        tree: &mut BoxTree<'_>,
        (root, root_slot): (NodeId, usize),
    ) -> (RegionRecord, RegionContent) {
        let (mut members, mut content) = (Vec::new(), RegionContent::default());
        let source = self.source;
        let mut template =
            crate::layout::boxes::instance::node_free(source, root).map(|instance| {
                let indices = crate::layout::boxes::instance::element_indices(instance);
                (instance, indices.into_iter())
            });
        let mut member_of = vec![None; tree.boxes.len()];
        let mut parent_of = vec![None; tree.boxes.len()];
        for slot in 0..tree.boxes.len() {
            tree.boxes[slot]
                .children
                .iter()
                .for_each(|&child| parent_of[child] = Some(slot));
            let parent = parent_of[slot].and_then(|p| member_of[p]);
            match tree.boxes[slot].content {
                Content::Element(_) if slot == 0 => {}
                Content::Element(node) => {
                    member_of[slot] = Some(members.len());
                    content.order.push(Entry::Member(members.len()));
                    let mut member = self.member(tree, (node, slot), parent);
                    if let Some((instance, indices)) = template.as_mut() {
                        let index = indices
                            .next()
                            .expect("a template element for each element box");
                        let used = std::rc::Rc::clone(crate::layout::boxes::instance::used_of(
                            instance, index,
                        ));
                        member.takes_pointer = used.takes_pointer;
                        member.visible = used.visible;
                        member.template = Some(index);
                        // the member is named as its node would be: by its
                        // reserved id (E712 R3), so hits, cursors and the
                        // member's place answer for it, not for the root
                        member.node = instance.id_of(root, usize::from(index));
                        content.template_styles.push(used);
                    }
                    members.push(member);
                }
                Content::Text(_) => {
                    content.order.push(Entry::Run(content.runs.len()));
                    content.runs.push(run_record(tree, slot, parent));
                }
                Content::Vacant => {}
            }
        }
        (
            RegionRecord {
                root,
                root_slot,
                members,
            },
            content,
        )
    }

    fn member(
        &self,
        tree: &BoxTree<'_>,
        (node, slot): (NodeId, usize),
        parent: Option<usize>,
    ) -> Member {
        let own = &tree.boxes[slot];
        let location = tree.lanes.taffy_location(slot, &own.layout);
        let padding = own.layout.padding;
        let used = &self.source.used[&node];
        Member {
            node,
            slot,
            parent,
            location: [location.x, location.y],
            size: [own.layout.size.width, own.layout.size.height],
            padding: [padding.left, padding.right, padding.top, padding.bottom],
            border: [own.layout.border.left, own.layout.border.top],
            takes_pointer: used.takes_pointer,
            visible: used.visible,
            template: None,
        }
    }
}

impl RegionEval for NestedBoxes<'_> {
    fn alike(&mut self, theirs: NodeId, ours: NodeId) -> bool {
        self.members_alike(theirs, ours)
    }

    fn reuses(&self) -> bool {
        self.reuse
    }

    fn lookup_hash(&mut self, root: NodeId) -> Option<u64> {
        self.reuse.then(|| self.fingerprint(root))
    }

    fn copied(&mut self, theirs: NodeId, ours: (NodeId, usize)) {
        self.copies.push((theirs, ours));
        self.rows.remove(&ours.0);
        self.drop_at_copy(ours.0);
    }

    fn lay_out(
        &mut self,
        root: (NodeId, usize),
        inputs: LayoutInput,
        block: Option<&mut BlockContext<'_>>,
        mut shared: RegionShared<'_>,
    ) -> LayoutOutput {
        self.counts.evaluations += 1;
        #[cfg(feature = "e712-node-free")]
        note_ask(&inputs);
        if let Some(output) = self.node_free_size(root.0, &inputs) {
            return output;
        }
        if let Some((asked, output)) = self.node_free_runs.get(&root.0) {
            if same_run(asked, &inputs) {
                return output.clone();
            }
        }
        if let Some(output) = self.kept_row_answer(root.0, &inputs) {
            return output;
        }
        let (boxes, parts) = self.taken(root.0);
        let (boxes, mut parts) = match self.row_answer(root, &inputs, (boxes, parts), &mut shared) {
            Ok(output) => return output,
            Err(left) => left,
        };
        let mut lanes = std::mem::take(&mut parts.lanes);
        let mut tree = parts.tree(boxes, shared, &mut lanes);
        tree.row_programs =
            crate::layout::boxes::instance::node_free(self.source, root.0).is_some();
        let output = tree.lay_out(TaffyId::from(0usize), inputs, block);
        let last = inputs.run_mode == RunMode::PerformLayout || !self.keep;
        if inputs.run_mode == RunMode::PerformLayout {
            if crate::layout::boxes::instance::node_free(self.source, root.0).is_some() {
                self.node_free_runs.insert(root.0, (inputs, output.clone()));
            }
            let (record, content) = self.record(&mut tree, root);
            self.records.insert(root.0, record);
            self.contents.insert(root.0, content);
            // the record is the nested tree's now, written at no size
            // of the row program's: a kept shape answers no layout run
            // from it (`kept_row_answer`) until the program records again
            if let Some(shape) = self.rows.get_mut(&root.0) {
                shape.recorded = None;
            }
        }
        let (boxes, mut parts) = keep_part::TreeParts::taken_back(tree);
        parts.lanes = lanes;
        if last {
            self.counts.nested_lookups += parts.alike.lookups as usize;
            self.counts.nested_lanes += parts.lane_counts.lanes;
            self.release(boxes);
        } else {
            self.keep_sized(root.0, boxes, parts);
        }
        output
    }
}

impl NestedBoxes<'_> {
    /// A node-free root asked only its size, when its style and the ask
    /// decide it: Taffy's leaf answer (`compute_leaf_layout`), which asks
    /// for no content then, with no nested tree. Any ask that needs the
    /// content, or resolves a calc, goes to the nested tree (E712 proof
    /// mode; other regions are asked in full).
    fn node_free_size(&self, root: NodeId, inputs: &LayoutInput) -> Option<LayoutOutput> {
        if inputs.run_mode != RunMode::ComputeSize {
            return None;
        }
        let instance = crate::layout::boxes::instance::node_free(self.source, root)?;
        let empty = crate::layout::boxes::instance::out_of_flow_only(instance);
        let style = &self.source.used.get(&root)?.layout;
        let (content, calc) = (std::cell::Cell::new(false), std::cell::Cell::new(false));
        let output = taffy::compute_leaf_layout(
            *inputs,
            &**style,
            |_, _| {
                calc.set(true);
                0.0
            },
            // a root of no in-flow content has none to measure
            |_, _| {
                content.set(!empty);
                taffy::Size::ZERO
            },
        );
        (!content.get() && !calc.get()).then_some(output)
    }
}

/// Whether a node-free root's run under `asked` answers `inputs` too:
/// the same inputs but perhaps the parent's height, with both sides of
/// the root known. Its size is then the known size, its padding and
/// border resolve against the parent's width, and its members are laid
/// out against its own size, so the parent's height reaches nothing in
/// the run. (On a node-built row the root runs again and its children
/// answer from their caches, whose keys hold the row's size.)
fn same_run(asked: &LayoutInput, inputs: &LayoutInput) -> bool {
    let known = inputs.known_dimensions;
    let parent_width = |input: &LayoutInput| input.parent_size.width;
    let rest = |input: &LayoutInput| LayoutInput {
        parent_size: taffy::Size::NONE,
        ..*input
    };
    known.width.is_some()
        && known.height.is_some()
        && parent_width(asked) == parent_width(inputs)
        && rest(asked) == rest(inputs)
}

#[cfg(feature = "e712-node-free")]
thread_local! {
    /// Each kind of ask the evaluator met, counted (E712 proof mode's
    /// diagnosis; taken by `Document::e712_asks_taken`).
    pub(crate) static ASKS: std::cell::RefCell<std::collections::BTreeMap<String, usize>> =
        std::cell::RefCell::default();
    /// The layout passes since the asks were last taken.
    pub(crate) static PASS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(feature = "e712-node-free")]
fn note_ask(inputs: &LayoutInput) {
    let kind = |space: taffy::AvailableSpace| match space {
        taffy::AvailableSpace::Definite(_) => "definite",
        taffy::AvailableSpace::MinContent => "min",
        taffy::AvailableSpace::MaxContent => "max",
    };
    let pass = PASS.with(std::cell::Cell::get);
    let ask = format!(
        "pass {pass} {:?} {:?} known {:?} avail w {} h {} parent {:?} axis {:?}",
        inputs.run_mode,
        inputs.sizing_mode,
        inputs.known_dimensions,
        kind(inputs.available_space.width),
        kind(inputs.available_space.height),
        inputs.parent_size,
        inputs.axis,
    );
    ASKS.with(|asks| *asks.borrow_mut().entry(ask).or_default() += 1);
}

/// The text box in `slot`'s run, moved out, under the member `parent`.
fn run_record(tree: &mut BoxTree<'_>, slot: usize, parent: Option<usize>) -> RunRecord {
    let location = tree.lanes.taffy_location(slot, &tree.boxes[slot].layout);
    let own = &mut tree.boxes[slot];
    let size = [own.layout.size.width, own.layout.size.height];
    let Content::Text(run) = std::mem::replace(&mut own.content, Content::Vacant) else {
        unreachable!("slot {slot} holds a text box");
    };
    RunRecord {
        parent,
        location: [location.x, location.y],
        size,
        run,
    }
}

#[path = "region_nested_reuse.rs"]
mod reuse_part;

#[path = "region_nested_row.rs"]
mod row_part;

#[path = "region_nested_keep.rs"]
mod keep_part;
pub(crate) use keep_part::GuardBuilt;
