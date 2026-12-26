//! The shapes a row bound adds up: a box's height, exact or at most,
//! how far its descendants reach past it, and where a box of definite
//! height places each in-flow child.

/// How far a box's descendants reach past its own border box, never
/// negative; the ink reach is at least the box reach.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Reach {
    pub(super) box_above: f32,
    pub(super) box_below: f32,
    pub(super) ink_above: f32,
    pub(super) ink_below: f32,
}

impl Reach {
    pub(super) fn join(&mut self, other: Reach) {
        self.box_above = self.box_above.max(other.box_above);
        self.box_below = self.box_below.max(other.box_below);
        self.ink_above = self.ink_above.max(other.ink_above);
        self.ink_below = self.ink_below.max(other.ink_below);
    }

    /// The reach past a box `height` tall of a child whose box lies in
    /// `lo..hi` from that box's top and reaches `child` past itself.
    pub(super) fn of_child(lo: f32, hi: f32, height: f32, child: Reach) -> Self {
        Self {
            box_above: (child.box_above - lo).max(0.0),
            box_below: (hi + child.box_below - height).max(0.0),
            ink_above: (child.ink_above - lo).max(0.0),
            ink_below: (hi + child.ink_below - height).max(0.0),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Height {
    Exact(f32),
    AtMost(f32),
}

impl Height {
    pub(super) fn most(self) -> f32 {
        match self {
            Self::Exact(height) | Self::AtMost(height) => height,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Shape {
    pub(super) height: Height,
    pub(super) reach: Reach,
}

/// An in-flow child: its shape, margins, and how its parent aligns it
/// when the parent is a flex row.
pub(super) struct Flow {
    pub(super) shape: Shape,
    pub(super) margins: [f32; 2],
    pub(super) align: Align,
    /// An anonymous text box: stretched, its lines still start at its top.
    pub(super) text: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Align {
    Stretch,
    Start,
    End,
    Center,
}

/// A box's own vertical edges: border and padding at the top and at the
/// bottom, its height when definite.
pub(super) struct Own {
    pub(super) top: f32,
    pub(super) bottom: f32,
    pub(super) height: Option<f32>,
}

/// What a box's in-flow children add up to as they are read: their
/// reach past the box and, for an auto-height box, the most its content
/// can be tall.
pub(super) struct Content {
    pub(super) flex: bool,
    pub(super) reach: Reach,
    /// Where the next block child can end at the latest, from the box's top.
    pub(super) stacked: f32,
    /// A flex row's tallest item so far, a block's children stacked.
    pub(super) most: f32,
}

impl Content {
    /// Adds an in-flow child of the box whose edges are `own`. In a box
    /// of definite height a flex row places the child by its alignment
    /// and a block stacks it from its content's top; an auto-height box
    /// holds its in-flow children, so it takes the child's own reach.
    pub(super) fn add(&mut self, own: &Own, flow: &Flow) {
        let outer = flow.shape.height.most() + flow.margins[0] + flow.margins[1];
        self.most = if self.flex {
            self.most.max(outer)
        } else {
            self.most + outer
        };
        let Some(height) = own.height else {
            self.reach.join(flow.shape.reach);
            return;
        };
        let (top, bottom) = (own.top, height - own.bottom);
        let (lo, hi) = if self.flex {
            aligned(flow, (top, bottom))
        } else {
            self.stacked += outer;
            (top, self.stacked)
        };
        self.reach
            .join(Reach::of_child(lo, hi, height, flow.shape.reach));
    }
}

/// Where a flex item's box lies in a line from `top` to `bottom`.
fn aligned(flow: &Flow, (top, bottom): (f32, f32)) -> (f32, f32) {
    let most = flow.shape.height.most();
    let [margin_top, margin_bottom] = flow.margins;
    let outer = most + margin_top + margin_bottom;
    match flow.align {
        Align::Start | Align::Stretch => {
            let lo = top + margin_top;
            // a stretched text box is the line's height, its lines from its top
            let stretched = if flow.text && flow.align == Align::Stretch {
                bottom - top
            } else {
                0.0
            };
            (lo, lo + most.max(stretched))
        }
        Align::End => {
            let hi = bottom - margin_bottom;
            (hi - most, hi)
        }
        Align::Center => {
            let line = bottom - top;
            (
                top + (line - outer) / 2.0 + margin_top,
                top + f32::midpoint(line, outer) - margin_bottom,
            )
        }
    }
}
