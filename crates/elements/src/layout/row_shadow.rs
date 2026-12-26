//! What a row's descendants reach in the boxes as laid out: each
//! descendant box's border box and each text's ink, from one placement
//! of the page. Tests only: the full layout a row bound
//! (`row_bound.rs`) is held against.

use vapors_dom::NodeId;
use vapors_text::FontSystem;

use super::layout_box::{Content, LayoutBox};
use super::{BoxRect, KeptBoxes, TextCache};

/// What a row's descendants reach, as laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RowActual {
    /// The row's border box height.
    pub(crate) height: f32,
    /// The least top and greatest bottom of its descendants' boxes.
    pub(crate) boxes: [f32; 2],
    /// The same over their boxes and text ink.
    pub(crate) ink: [f32; 2],
    /// Descendant boxes, and the lines of the text with the most.
    pub(crate) count: usize,
    pub(crate) most_lines: usize,
}

impl KeptBoxes {
    /// Each of `rows`' descendants as laid out; `None` for a row with
    /// no box. The page's boxes are placed once for them all.
    pub(crate) fn row_actuals(
        &self,
        (fonts, texts): (&mut FontSystem, &mut TextCache),
        rows: &[NodeId],
    ) -> Vec<Option<RowActual>> {
        let boxes: &[LayoutBox] = &self.placed.boxes;
        let lanes = self.placed.lanes.borrow();
        let zero = vec![[0.0; 2]; boxes.len()];
        let (rects, _) = super::placed((boxes, &lanes), &zero, &|_| None);
        let mut index_of = rustc_hash::FxHashMap::default();
        for (index, own) in boxes.iter().enumerate() {
            if let Content::Element(node) = own.content {
                index_of.insert(node, index);
            }
        }
        let mut seen = vec![false; boxes.len()];
        rows.iter()
            .map(|row| {
                let at = *index_of.get(row)?;
                Some(self.actual_at((fonts, texts), (boxes, &rects), at, &mut seen))
            })
            .collect()
    }

    /// The reach of the descendants of the box at `at`.
    fn actual_at(
        &self,
        (fonts, texts): (&mut FontSystem, &mut TextCache),
        (boxes, rects): (&[LayoutBox], &[BoxRect]),
        at: usize,
        seen: &mut [bool],
    ) -> RowActual {
        let origin = rects[at];
        let mut actual = RowActual {
            height: origin.height,
            boxes: [0.0, origin.height],
            ink: [0.0, origin.height],
            count: 0,
            most_lines: 0,
        };
        // an out-of-flow box is its parent's child and its containing
        // block's hoisted box: seen once
        let mut visited = Vec::new();
        let mut pending: Vec<usize> = below(&boxes[at]).collect();
        while let Some(index) = pending.pop() {
            if std::mem::replace(&mut seen[index], true) {
                continue;
            }
            visited.push(index);
            pending.extend(below(&boxes[index]));
            let rect = rects[index];
            actual.count += 1;
            widen(&mut actual.boxes, rect.y - origin.y, rect.height);
            widen(&mut actual.ink, rect.y - origin.y, rect.height);
            if let Content::Text(run) = &boxes[index].content {
                let layout = texts.layout(fonts, self.scale, run, Some(rect.width));
                let ink = layout.ink();
                let top = rect.y - origin.y + ink.top / self.scale;
                widen(&mut actual.ink, top, (ink.bottom - ink.top) / self.scale);
                actual.most_lines = actual.most_lines.max(layout.lines().count());
            }
        }
        for index in visited {
            seen[index] = false;
        }
        actual
    }
}

/// The boxes directly under `own`: its children and the out-of-flow
/// boxes it is the containing block of.
fn below(own: &LayoutBox) -> impl Iterator<Item = usize> + '_ {
    own.children.iter().chain(own.hoisted.iter()).copied()
}

fn widen(span: &mut [f32; 2], top: f32, height: f32) {
    span[0] = span[0].min(top);
    span[1] = span[1].max(top + height);
}
