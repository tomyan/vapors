//! Differences between two consecutive retained paints. Resource identities are
//! held before the old parts release their slab entries.
use crate::{
    Painted,
    kept_box::BoxFrom,
    layout::{Content, LayoutBox},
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
    pub previous: u64,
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

    /// Identity used by the renderer to match its retained backing to this paint.
    #[must_use]
    pub fn paint_epoch(&self) -> u64 {
        self.receipt.epoch
    }
    /// Every changed fill since the supplied predecessor, when all changes are certified.
    #[must_use]
    pub fn changed_fills(&self, previous: u64) -> Option<&[FillChange]> {
        (previous == self.receipt.previous && self.receipt.safe_scene)
            .then_some(self.receipt.fills.as_deref())
            .flatten()
    }
}
struct Entry {
    item: Item,
    clip: Option<Clip>,
    res: Option<Rc<dyn Any>>,
    step: u8,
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
                step: step as u8,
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
            for (a, b) in old.iter().zip(new) {
                if a.clip != b.clip
                    || a.step != b.step
                    || !match (&a.res, &b.res) {
                        (Some(l), Some(r)) => Rc::ptr_eq(l, r),
                        (None, None) => true,
                        _ => false,
                    }
                {
                    return None;
                }
                if a.item == b.item {
                    continue;
                }
                let (Item::Quad(mut l), Item::Quad(r)) = (a.item, b.item) else {
                    return None;
                };
                let Content::Element(node) = boxes[slot].content else {
                    return None;
                };
                let before = l.background;
                l.background = r.background;
                if l != r || a.step != 0 {
                    return None;
                }
                let bounds = b.item.bounds();
                let bounds = b
                    .clip
                    .map_or(bounds, |c| bounds.intersection(c.bounds().grown(1.)));
                fills.push(FillChange {
                    node,
                    before,
                    after: r.background,
                    bounds,
                    quad: r,
                    clip: b.clip,
                });
            }
        }
        Some(fills)
    }
}
