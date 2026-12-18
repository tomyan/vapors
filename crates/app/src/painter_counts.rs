//! What the painter's last frame handed the GPU, by the kind of run that
//! issued it: counted on the CPU as each write and draw is issued, with
//! no readback and no wait.

use vapors_renderer::GpuWork;
use vapors_scene::Run;

use super::ScenePainter;

/// GPU work the painter's last frame ([`ScenePainter::draw`] or
/// [`ScenePainter::draw_over`]) issued, per kind of scene run, and the
/// items it culled, for diagnostics and tests. Structural: bytes,
/// calls and items, not time.
///
/// Reset when a frame starts; each run adds its work after it draws,
/// refused or not, so a refused frame holds the runs drawn before the
/// refusal and the part of the refused run issued before it. A refused
/// `draw_over` (a canvas background) draws nothing and leaves the frame
/// before it. Not counted: the clear (a render pass with no draw), and
/// what a `gpu-surface`'s own renderer issues on the queue or encoder
/// directly rather than through `SurfaceFrame::work`.
/// An `ElementsApp` frame that draws only damage regions draws a batch
/// once per region it meets, and counts each of those draws: its runs'
/// work counts once per region, and so does the batch, written in the
/// first region when its bytes are new and kept in each one after.
/// Before the first frame, all are 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct FrameCounts {
    /// Shadow runs: one draw per run, its instances and the viewport.
    pub shadows: GpuWork,
    /// Quad runs: one draw per run, its instances and the viewport.
    pub quads: GpuWork,
    /// Text runs: one draw per run, its vertices and blend
    /// uniform; the part of the atlas page its new glyphs changed.
    pub texts: GpuWork,
    /// Icon runs: one draw per run, its vertices and blend uniform; the
    /// part of the atlas page its new icon masks changed.
    pub icons: GpuWork,
    /// Closed-form shape runs: one draw per run, its instances and the
    /// viewport.
    pub shapes: GpuWork,
    /// Mesh shape runs: one draw per item, the run's instances and the
    /// viewport; and the frame's upload of mesh entries' triangles,
    /// with the entry buffer's growth and compaction.
    pub meshes: GpuWork,
    /// Bytes of mesh entries' triangles uploaded at the frame's start:
    /// those registered since the last frame; 0 on a frame that
    /// registers nothing, and for closed forms, which upload nothing.
    pub shape_bytes_uploaded: u64,
    /// Image runs: one draw per image item and its quad's vertices; an
    /// image's pixels, every mip level, the first frame that draws it.
    pub images: GpuWork,
    /// `gpu-surface` runs: one composition draw per surface item and its
    /// quad's vertices, and what each surface's renderer issued through
    /// `SurfaceFrame::work` in the frames that render it.
    pub surfaces: GpuWork,
    /// Scene items not drawn because nothing they paint falls inside the
    /// target under their clip (`Scene::batches`); culled surfaces are
    /// refused as clipped ones are. Set before any run draws, so a
    /// refused frame holds the whole scene's.
    pub culled: u64,
    /// Bind groups held after the frame: one per pipeline that has
    /// drawn (shadows, quads, shapes, text), one per image texture kept and
    /// one per surface backing. A texture dropped takes its bind group
    /// with it, so this falls when a frame stops drawing an image. A
    /// refused frame drops no texture and counts those still kept.
    pub bind_groups_kept: u64,
    /// Batches whose bytes the frame built and wrote into their
    /// pipeline's kept buffer: on their first draw, after their items
    /// changed, for images and surfaces on a target of another viewport
    /// (`painter_kept.rs`), and for text and icons after the atlas moved
    /// glyphs or an item resolved to another layout or icon
    /// (`painter_kept_text.rs`).
    pub batches_written: u64,
    /// Batches drawn from bytes kept from an earlier frame, with nothing
    /// built or written.
    pub batches_kept: u64,
    /// Bytes held in the pipelines' kept buffers after the frame: the
    /// batches it drew (those it did not draw are released), and every
    /// mesh entry's triangles, which the painter keeps for its life.
    pub retained_bytes: u64,
    /// Glyph and icon lookups in the atlas: 0 on a frame whose text and
    /// icon batches are all kept.
    pub atlas_lookups: u64,
    /// Entries of the transform table written: a frame's when its shift
    /// changed, a lane batch's rows' when their offsets did; 0 on an
    /// idle frame (`painter_transforms.rs`).
    pub transform_writes: u64,
    /// Bytes of those writes, 64 an entry.
    pub transform_bytes: u64,
    /// Entries of the clip table written (`painter_clips.rs`): every
    /// entry when the table's buffer is new, else a clip's when it is
    /// first drawn, its rectangle changes or its frame's entry moved, and
    /// a given-back entry's poison. A scroll writes those of the clips
    /// entering the view and the poison of those leaving it, none of
    /// those staying (a clip is in its frame's coordinates); an idle frame
    /// writes none.
    pub clip_writes: u64,
    /// Bytes of those writes, 48 an entry.
    pub clip_bytes: u64,
    /// Clip entries whose value changed, a given-back entry's poison
    /// included: unlike `clip_writes`, not the whole buffer a new table
    /// writes.
    pub clip_entries_changed: u64,
    /// Times the atlas cleared every pin to make room
    /// (`vapors_text::AtlasPins`): each makes every kept text and icon
    /// batch built again on its next draw.
    pub atlas_pin_clears: u64,
    /// The painter's 4x colour textures made this frame
    /// (`painter_multisampled.rs`): 1 on the first frame at a size at 4
    /// samples, and 0 after while the size holds; always 0 at 1.
    pub multisampled_made: u64,
    /// Draws of a damage region's quad and shadow batches kept to the
    /// strips outside an opaque quad over them (`painter_cover.rs`).
    pub(crate) draws_under_cover: u64,
    /// How the frame drew: set by an `ElementsApp`, `Unreported` in a
    /// painter's own counts.
    pub drew: crate::Drew,
}

impl FrameCounts {
    /// The frame's work over every kind of run.
    #[must_use]
    pub fn total(&self) -> GpuWork {
        self.shadows
            + self.quads
            + self.shapes
            + self.meshes
            + self.texts
            + self.icons
            + self.images
            + self.surfaces
    }

    /// Bind groups the frame made, over every kind of run: 0 on a frame
    /// whose pipelines, textures and surfaces had all drawn before.
    #[must_use]
    pub fn bind_groups_made(&self) -> u64 {
        self.total().bind_groups_made
    }

    /// Uniform values the frame wrote, over every kind of run: 0 when
    /// every viewport and blend parameter pair was seen before.
    #[must_use]
    pub fn uniform_writes(&self) -> u64 {
        self.total().uniform_writes
    }

    /// Kept-byte buffers grown in the frame: their live ranges copied
    /// into a buffer twice the size.
    #[must_use]
    pub fn retained_grown(&self) -> u64 {
        self.total().retained_grown
    }

    /// Kept-byte buffers compacted in the frame: their live ranges
    /// copied, packed, into a buffer of the same size.
    #[must_use]
    pub fn retained_compacted(&self) -> u64 {
        self.total().retained_compacted
    }

    /// Bytes of glyph atlas uploaded: by text runs and icon runs.
    #[must_use]
    pub fn atlas_bytes(&self) -> u64 {
        self.texts.texture_bytes + self.icons.texture_bytes
    }

    fn of_kind(&mut self, run: &Run) -> &mut GpuWork {
        match run {
            Run::Shadows(_) => &mut self.shadows,
            Run::Quads(_) => &mut self.quads,
            Run::Shapes(_) => &mut self.shapes,
            Run::Meshes(_) => &mut self.meshes,
            Run::Texts(_) => &mut self.texts,
            Run::Icons(_) => &mut self.icons,
            Run::Images(_) => &mut self.images,
            Run::Surfaces(_) => &mut self.surfaces,
        }
    }
}

impl ScenePainter {
    /// What the last frame handed the GPU: see [`FrameCounts`].
    #[must_use]
    pub fn frame_counts(&self) -> FrameCounts {
        self.counts
    }

    /// Reports how the frame just painted drew (`ElementsApp`).
    pub(crate) fn note_drew(&mut self, drew: crate::Drew) {
        self.counts.drew = drew;
    }

    /// Counts a frame that painted nothing: its work 0, what is held
    /// after it as after the last. The kept batches' counters still hold
    /// the last painted frame's, so they are set to 0 here.
    pub(super) fn count_nothing_painted(&mut self) {
        self.begin_counts();
        self.end_counts();
        (self.counts.batches_written, self.counts.batches_kept) = (0, 0);
    }

    /// Starts a frame's counts at 0.
    pub(super) fn begin_counts(&mut self) {
        self.counts = FrameCounts {
            atlas_lookups: self.atlas.lookups(),
            atlas_pin_clears: self.atlas.pin_clears(),
            ..FrameCounts::default()
        };
        let leftover = self.take_work();
        debug_assert_eq!(
            leftover,
            GpuWork::default(),
            "work issued outside a counted run; every run goes through draw_run"
        );
    }

    /// Records what is kept after the frame's drops.
    pub(super) fn end_counts(&mut self) {
        self.counts.bind_groups_kept = self.shadows.bind_groups_kept()
            + self.quads.bind_groups_kept()
            + self.closed_forms.bind_groups_kept()
            + self.meshes.bind_groups_kept()
            + self.text.bind_groups_kept()
            + self.textures.bind_groups_kept()
            + self.surfaces.bind_groups_kept();
        (self.counts.batches_written, self.counts.batches_kept) = self.kept.drawn();
        self.counts.multisampled_made = self.multisampled.take_made();
        (self.counts.transform_writes, self.counts.transform_bytes) =
            self.transforms.table.take_written();
        (self.counts.clip_writes, self.counts.clip_bytes) = self.clips.table.take_written();
        self.counts.clip_entries_changed = self.clips.table.take_changed();
        self.counts.retained_bytes = self.retained_bytes() + self.mesh_entries.bytes();
        self.counts.atlas_lookups = self.atlas.lookups() - self.counts.atlas_lookups;
        self.counts.atlas_pin_clears = self.atlas.pin_clears() - self.counts.atlas_pin_clears;
    }

    /// Adds the work issued since the last take to `run`'s kind.
    pub(super) fn count_run(&mut self, run: &Run) {
        let work = self.take_work();
        *self.counts.of_kind(run) += work;
    }

    /// The work every pipeline issued since the last take. One run draws
    /// at a time, so it is that run's.
    pub(super) fn take_work(&self) -> GpuWork {
        self.shadows.take_work()
            + self.quads.take_work()
            + self.closed_forms.take_work()
            + self.meshes.take_work()
            + self.text.take_work()
            + self.images.take_work()
            + self.textures.take_work()
            + self.surfaces.take_work()
    }
}
