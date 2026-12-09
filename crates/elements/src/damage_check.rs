//! A debug build's check of a repaint's damage (`damage.rs`): every
//! item on the page whose ink, item or resource differs between the
//! paint before and the paint after must lie inside one damage rect,
//! else it panics naming the item. Items are compared as a multiset
//! keyed by the item on the page, its clip and the text, image or icon
//! it draws (by identity), so an item that moved, changed or came or
//! went is checked at both its places. Order is not compared: the GPU
//! tests hold a damaged draw to a full one (app `gpu_damage_*`).

use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;

use vapors_scene::{Clip, Item, Rect};

use crate::kept_box::KeptBox;
use crate::painted::Painted;

/// Every item of a paint, as (key, ink on the page); and what its items
/// draw, held so no address in a key is reused by the paint after.
pub(crate) struct Snapshot {
    items: HashMap<String, Vec<Rect>>,
    held: Vec<Rc<dyn Any>>,
}

impl Snapshot {
    /// Every item of `painted` in a frame it holds.
    pub(crate) fn of(painted: &Painted) -> Self {
        let mut snapshot = Self {
            items: HashMap::new(),
            held: Vec::new(),
        };
        let in_frame = |kept: &&KeptBox| painted.frames.get(kept.from.frame).is_some();
        for kept in painted.kept_boxes.iter().flatten().filter(in_frame) {
            for scene in [&kept.own.scene, kept.outline(), kept.thumb()] {
                let items = scene.items().iter().zip(scene.clips());
                items.for_each(|(item, clip)| snapshot.add(painted, kept.from.frame, (item, clip)));
            }
        }
        snapshot
    }

    /// Adds `item` under `clip` in `frame`, unless the clip hides it.
    fn add(&mut self, painted: &Painted, frame: usize, (item, clip): (&Item, Option<Clip>)) {
        let Some(ink) = crate::damage::item_ink(painted, frame, item, clip) else {
            return;
        };
        let (placed, clip) = painted.frames.item(frame, item, clip);
        let drawn = resource(painted, item);
        let at = (drawn.as_ref()).map_or(0, |r| Rc::as_ptr(r).cast::<()>() as usize);
        self.held.extend(drawn);
        let key = format!("{:?} {clip:?} {at}", unnamed(placed));
        self.items.entry(key).or_default().push(ink);
    }
}

/// Panics, naming the item, when an item that differs between `before`
/// and `after` lies outside every rect of `after`'s damage. Does nothing
/// with no `before` (a release build, or declined before reading) or
/// when the damage is unknown.
pub(crate) fn assert_covered(before: Option<Snapshot>, after: &Painted) {
    let (Some(before), Ok(rects)) = (before, &after.damage.rects) else {
        return;
    };
    let now = Snapshot::of(after);
    for (key, ink) in differing(&before, &now).chain(differing(&now, &before)) {
        assert!(
            rects.iter().any(|r| inside(ink, *r)),
            "a repaint changed an item outside its damage rects: {key} at {ink:?}, rects \
             {rects:?}: a slot that changed was not read (paint_partial_damage.rs); \
             reproduce with `cargo xtask test`"
        );
    }
}

/// The items of `a` that `b` has fewer of, with their ink.
fn differing<'a>(a: &'a Snapshot, b: &'a Snapshot) -> impl Iterator<Item = (&'a String, Rect)> {
    a.items.iter().flat_map(move |(key, inks)| {
        let kept = b.items.get(key).map_or(0, Vec::len);
        inks.iter().skip(kept).map(move |ink| (key, *ink))
    })
}

fn inside(ink: Rect, r: Rect) -> bool {
    r.left <= ink.left && r.top <= ink.top && r.right >= ink.right && r.bottom >= ink.bottom
}

/// `item` with its slab id cleared, as two paints number them apart.
fn unnamed(mut item: Item) -> Item {
    match &mut item {
        Item::Text { text, .. } => text.0 = 0,
        Item::Icon { icon, .. } => icon.0 = 0,
        Item::Image { image, .. } => image.0 = 0,
        Item::Surface { .. } | Item::Shape(_) | Item::Quad(_) | Item::Shadow(_) => {}
    }
    item
}

/// What `item` draws, so equal items drawing different texts, images
/// or icons differ.
fn resource(painted: &Painted, item: &Item) -> Option<Rc<dyn Any>> {
    match item {
        Item::Text { text, .. } => Some(painted.text(*text).clone()),
        Item::Icon { icon, .. } => Some(painted.icon(*icon).clone()),
        Item::Image { image, .. } => Some(painted.image(*image).clone()),
        Item::Surface { .. } | Item::Shape(_) | Item::Quad(_) | Item::Shadow(_) => None,
    }
}
