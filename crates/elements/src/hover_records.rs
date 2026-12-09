//! Differences between two consecutive retained paints. Resource identities are
//! held before the old parts release their slab entries.
use crate::{
    Painted,
    kept_box::BoxFrom,
    layout::{Content, LayoutBox},
    paint::PaintInput,
};
use std::{
    any::Any,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};
use vapors_scene::{Clip, Color, Item, Quad, Rect};

/// A quad whose background color alone changed in a certified repaint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FillChange {
    /// Element that emitted the quad.
    pub node: vapors_dom::NodeId,
    /// Previous background color.
    pub before: Color,
    /// Current background color.
    pub after: Color,
    /// Clipped conservative paint bounds in device pixels.
    pub bounds: Rect,
    /// Current quad in device coordinates.
    pub quad: Quad,
    /// Clip applied to the quad in device coordinates.
    pub clip: Option<Clip>,
}
#[derive(Default)]
pub(crate) struct Receipt {
    pub epoch: u64,
    /// The revision this paint replaced, `None` when it replaced an
    /// untracked paint or none.
    pub previous: Option<u64>,
    pub safe_scene: bool,
    pub fills: Option<Vec<FillChange>>,
}
pub(crate) fn epoch() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |x| x.checked_add(1))
        .expect("paint revision exhausted")
}
impl Painted {
    /// Whether this paint contains only content whose changes the paint records can certify.
    #[must_use]
    pub fn can_retain_hover_backing(&self) -> bool {
        self.receipt.safe_scene
    }

    /// This paint's revision, which a renderer keeps with the backing it
    /// drew from this paint and later gives to [`Painted::changed_fills`].
    /// `None` when the document tracked no hover-fill site for this paint,
    /// whose changes are then never certified.
    #[must_use]
    pub fn paint_epoch(&self) -> Option<u64> {
        (self.receipt.epoch != 0).then_some(self.receipt.epoch)
    }
    /// Every fill changed since revision `previous`, when this paint
    /// certifies that nothing else changed. `None` (unknown, never an
    /// empty list) when `previous` is not the revision this paint
    /// replaced (a paint in between was not drawn), when the scene holds
    /// content that can change without a repaint (a live surface or
    /// runtime shape), or when the repaint changed more than fills.
    /// `Some` of an empty list: nothing visible changed.
    #[must_use]
    pub fn changed_fills(&self, previous: u64) -> Option<&[FillChange]> {
        (self.receipt.previous == Some(previous) && self.receipt.safe_scene)
            .then_some(self.receipt.fills.as_deref())
            .flatten()
    }
}
struct Entry {
    item: Item,
    clip: Option<Clip>,
    res: Option<Rc<dyn Any>>,
    step: usize,
}
pub(crate) struct Prior(Vec<(usize, Vec<Entry>)>);
fn entries(p: &Painted, slot: usize) -> Option<Vec<Entry>> {
    let k = p.kept_boxes.get(slot)?.as_ref()?;
    let mut entries = Vec::new();
    for (step, scene) in [&k.own.scene, k.outline(), k.thumb()]
        .into_iter()
        .enumerate()
    {
        for (item, clip) in scene.items().iter().zip(scene.clips()) {
            let (mut item, clip) = p.frames.item(k.from.frame, item, clip);
            let res: Option<Rc<dyn Any>> = match &mut item {
                Item::Text { text, .. } => {
                    let v = p.text(*text).clone();
                    text.0 = 0;
                    Some(v)
                }
                Item::Icon { icon, .. } => {
                    let v = p.icon(*icon).clone();
                    icon.0 = 0;
                    Some(v)
                }
                Item::Image { image, .. } => {
                    let v = p.image(*image).clone();
                    image.0 = 0;
                    Some(v)
                }
                Item::Quad(_) | Item::Shadow(_) => None,
                Item::Surface { .. } | Item::Shape(_) => return None,
            };
            entries.push(Entry {
                item,
                clip,
                res,
                step,
            });
        }
    }
    Some(entries)
}
impl Prior {
    pub fn read(p: &Painted, slots: &[(usize, BoxFrom)]) -> Option<Self> {
        slots
            .iter()
            .map(|(i, _)| Some((*i, entries(p, *i)?)))
            .collect::<Option<Vec<_>>>()
            .map(Self)
    }
    pub fn compare(self, p: &Painted, boxes: &[LayoutBox]) -> Option<Vec<FillChange>> {
        let mut fills = Vec::new();
        for (slot, old) in self.0 {
            let new = entries(p, slot)?;
            if new.len() != old.len() {
                return None;
            }
            for (a, b) in old.iter().zip(&new) {
                fills.extend(change(a, b, &boxes[slot]).ok()?);
            }
        }
        Some(fills)
    }
}

/// A change between two paints' entries that the records cannot certify.
struct Uncertified;

/// How entry `a` of the old paint became `b`: `Ok(None)` unchanged,
/// `Ok(Some(fill))` only an element's own quad's background changed.
fn change(a: &Entry, b: &Entry, owner: &LayoutBox) -> Result<Option<FillChange>, Uncertified> {
    if a.clip != b.clip || a.step != b.step || !same_resource(a.res.as_ref(), b.res.as_ref()) {
        return Err(Uncertified);
    }
    if a.item == b.item {
        return Ok(None);
    }
    fill_change(a, b, owner).map(Some).ok_or(Uncertified)
}

/// The fill change from `a` to `b` when both are the owner element's own
/// quad (step 0) and differ only in background.
fn fill_change(a: &Entry, b: &Entry, owner: &LayoutBox) -> Option<FillChange> {
    let (Item::Quad(mut l), Item::Quad(r), 0) = (a.item, b.item, a.step) else {
        return None;
    };
    let Content::Element(node) = owner.content else {
        return None;
    };
    let before = l.background;
    l.background = r.background;
    if l != r {
        return None;
    }
    let bounds = b.item.bounds();
    let bounds = (b.clip).map_or(bounds, |c| bounds.intersection(c.bounds().grown(1.)));
    let (after, quad, clip) = (r.background, r, b.clip);
    Some(FillChange {
        node,
        before,
        after,
        bounds,
        quad,
        clip,
    })
}

fn same_resource(a: Option<&Rc<dyn Any>>, b: Option<&Rc<dyn Any>>) -> bool {
    match (a, b) {
        (Some(l), Some(r)) => Rc::ptr_eq(l, r),
        (None, None) => true,
        _ => false,
    }
}

/// What a repaint keeps from the paint it replaces to write its receipt.
pub(crate) struct Before {
    track: bool,
    previous: Option<u64>,
    steady: bool,
}

impl Before {
    /// `last`'s revision, and whether its canvas, scale and scene let
    /// the repaint `started` from it certify fills. `track`: the pointer
    /// is on a hover-fill site, the only time records are made.
    // Exact: any change of scale repaints every box, which the records do not certify.
    #[allow(clippy::float_cmp)]
    pub fn of(last: Option<&Painted>, started: &Painted, track: bool) -> Self {
        let steady = last.is_some_and(|p| {
            p.canvas == started.canvas && p.scale == started.scale && p.receipt.safe_scene
        });
        let previous = last.and_then(Painted::paint_epoch);
        Self {
            track,
            previous,
            steady,
        }
    }

    /// The records of the slots about to be painted again, when tracking
    /// and the update repaints `in_place` (`paint_partial::in_place`).
    pub fn read(
        &self,
        painted: &Painted,
        again: &[(usize, BoxFrom)],
        in_place: bool,
    ) -> Option<Prior> {
        let read = self.track && self.steady && in_place;
        read.then(|| Prior::read(painted, again)).flatten()
    }

    /// `painted`'s receipt: the default (no revision) when not tracking,
    /// else a new revision with the fills changed since the replaced one
    /// when `prior` compares.
    pub fn receipt(
        &self,
        painted: &Painted,
        input: &PaintInput<'_>,
        prior: Option<Prior>,
        boxes: &[LayoutBox],
    ) -> Receipt {
        if !self.track {
            return Receipt::default();
        }
        // External surface contents and runtime shape entries may change without a box repaint.
        let safe_scene =
            painted.slabs.surfaces.live() == 0 && !input.shapes.borrow().cache.has_live_shapes();
        Receipt {
            epoch: epoch(),
            previous: self.previous,
            safe_scene,
            fills: prior.and_then(|before| before.compare(painted, boxes)),
        }
    }
}
