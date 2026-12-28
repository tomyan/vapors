//! Whether one template element can be a region member as the styles
//! analysis fixes it (E559 P2, private): every longhand the run-time
//! guard reads takes one eligible value in every state. A longhand
//! decided at run time among conditional rules is refused (E600-S2b,
//! the simplest rule first); an element the analysis cannot judge is
//! named so, never marked. A hint only: the run-time guard
//! (`elements/src/layout/region_build.rs`) verifies every mark.

use vapors_css::property::PropertyId;
use vapors_css::property::longhands::{
    ANIMATION_NAME, BORDER_BOTTOM_LEFT_RADIUS, BORDER_BOTTOM_RIGHT_RADIUS, BORDER_TOP_LEFT_RADIUS,
    BORDER_TOP_RIGHT_RADIUS, BOX_SHADOW, DISPLAY, OUTLINE_STYLE, OVERFLOW_X, OVERFLOW_Y, POSITION,
    TRANSITION_PROPERTY, Z_INDEX,
};
use vapors_css::token::TokenKind;

use super::key_winners::Winners;
use super::region_unmatched::Effective;

/// What the analysis says of one element as a region member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Judged {
    Eligible,
    /// A guard longhand decided at run time, named.
    Variable(&'static str),
    /// A tag or a guard longhand's value the run-time guard refuses.
    Refused(&'static str),
    /// The analysis holds no element here, or was given no other sheets.
    Unjudgeable,
}

/// Tags whose content is boxes and text alone (no box-content painter).
const PLAIN_TAGS: &[&str] = &[
    "div", "span", "p", "section", "article", "header", "footer", "main", "nav", "aside", "ul",
    "ol", "li", "h1", "h2", "h3", "h4", "h5", "h6",
];

/// Each guard longhand of a member but `display` and the corner radii,
/// and the one keyword it may take.
const KEYWORDS: &[(PropertyId, &str)] = &[
    (POSITION, "static"),
    (Z_INDEX, "auto"),
    (OVERFLOW_X, "visible"),
    (OVERFLOW_Y, "visible"),
    (OUTLINE_STYLE, "none"),
    (BOX_SHADOW, "none"),
    (TRANSITION_PROPERTY, "none"),
    (ANIMATION_NAME, "none"),
];

/// The corner radii. Each is zero on a root: a rounded root's part
/// holds its own hit alone (the run-time guard's `root_part`). A member
/// may be rounded where the walk says its root would be a row of items
/// and it is a pill (`region_pill.rs`) or a centred text
/// (`region_centred.rs`): the run-time guard holds a root with a
/// rounded member to the row program's form
/// (`elements/src/layout/region_style.rs` `rounded`).
const RADII: [PropertyId; 4] = [
    BORDER_TOP_LEFT_RADIUS,
    BORDER_TOP_RIGHT_RADIUS,
    BORDER_BOTTOM_LEFT_RADIUS,
    BORDER_BOTTOM_RIGHT_RADIUS,
];

/// The `display` values that lay an element out as a box of its own.
const BOX_DISPLAYS: &[&str] = &["block", "flex", "grid"];

/// The same as a flex or grid item, blockified.
const ITEM_DISPLAYS: &[&str] = &[
    "block",
    "flex",
    "grid",
    "inline",
    "inline-block",
    "inline-flex",
    "inline-grid",
];

/// The `display` values whose children are flex or grid items.
const ITEM_PARENTS: &[&str] = &["flex", "grid", "inline-flex", "inline-grid"];

impl Winners<'_> {
    /// The element at `position`, tag `tag`, judged as a region member.
    /// The element at `position` judged as a region root: the run-time
    /// guard (`admit_root`) refuses a root that clips or scrolls, or
    /// whose corners are rounded.
    pub(super) fn region_root(&self, position: (usize, usize)) -> Judged {
        if !self.judges(position) {
            return Judged::Unjudgeable;
        }
        if let Some(name) = self.bound_among(position, RADII.into_iter()) {
            return Judged::Refused(name);
        }
        let overflow =
            [OVERFLOW_X, OVERFLOW_Y].map(|id| self.longhand_keyword(position, id, &["visible"]));
        let radii = RADII.map(|id| self.longhand_zero(position, id));
        let mut judged = overflow.into_iter().chain(radii);
        judged
            .find(|j| *j != Judged::Eligible)
            .unwrap_or(Judged::Eligible)
    }

    /// A flex or grid item is blockified (CSS Display 3, 2.7), so an
    /// inline-level element under `parent` has a box when `parent`'s
    /// constant `display` lays its children out as items. `item` says
    /// that the element would be an item of a root whose children are
    /// all leaves: where a rounded member may stand, when it is a pill
    /// or a centred text.
    pub(super) fn region_member(
        &self,
        (position, tag): ((usize, usize), &str),
        parent: (usize, usize),
        item: bool,
    ) -> Judged {
        if !self.judges(position) {
            return Judged::Unjudgeable;
        }
        if !PLAIN_TAGS.contains(&tag) {
            return Judged::Refused("tag");
        }
        if let Some(name) = self.bound_guard(position) {
            return Judged::Refused(name);
        }
        let displays = if self.lays_out_items(parent) {
            ITEM_DISPLAYS
        } else {
            BOX_DISPLAYS
        };
        let display = self.display(position, displays);
        if display != Judged::Eligible {
            return display;
        }
        let rounded = self.rounded(position);
        let shaped = item && (self.pill(position, parent) || self.centred_text(position, parent));
        if rounded != Judged::Eligible && !shaped {
            return rounded;
        }
        let mut judged = KEYWORDS
            .iter()
            .map(|&(id, word)| self.longhand_keyword(position, id, &[word]));
        judged
            .find(|j| *j != Judged::Eligible)
            .unwrap_or(Judged::Eligible)
    }

    /// Eligible when every corner radius at `position` is undeclared or
    /// zero; else the first that is not, refused or variable.
    fn rounded(&self, position: (usize, usize)) -> Judged {
        let mut radii = RADII.map(|id| self.longhand_zero(position, id)).into_iter();
        radii
            .find(|j| *j != Judged::Eligible)
            .unwrap_or(Judged::Eligible)
    }

    /// `display` at `position`: one keyword among `words`, or
    /// undeclared (initial `inline`) when `words` holds `inline`.
    fn display(&self, position: (usize, usize), words: &[&str]) -> Judged {
        match self.effective(position, DISPLAY) {
            Effective::Undeclared if words.contains(&"inline") => Judged::Eligible,
            Effective::Undeclared => Judged::Refused("display"),
            _ => self.longhand_keyword(position, DISPLAY, words),
        }
    }

    /// Whether the element at `parent` has one `display` among `ITEM_PARENTS`.
    fn lays_out_items(&self, parent: (usize, usize)) -> bool {
        !matches!(self.effective(parent, DISPLAY), Effective::Undeclared)
            && self.longhand_keyword(parent, DISPLAY, ITEM_PARENTS) == Judged::Eligible
    }

    /// A guard longhand a `style:` binding of the element sets at run time.
    fn bound_guard(&self, position: (usize, usize)) -> Option<&'static str> {
        let guards = KEYWORDS
            .iter()
            .map(|&(id, _)| id)
            .chain([DISPLAY])
            .chain(RADII);
        self.bound_among(position, guards)
    }

    /// The first of `longhands` a `style:` binding of the element sets
    /// at run time.
    fn bound_among(
        &self,
        position: (usize, usize),
        longhands: impl Iterator<Item = PropertyId>,
    ) -> Option<&'static str> {
        let bound = self.bound(position);
        longhands
            .map(PropertyId::name)
            .find(|name| bound.iter().any(|b| b.css_name() == *name))
    }

    /// `id` at `position` is undeclared (its initial value is the
    /// eligible one for every guard longhand but `display`), or one
    /// keyword among `words` (`region_unmatched.rs`).
    pub(super) fn longhand_keyword(
        &self,
        position: (usize, usize),
        id: PropertyId,
        words: &[&str],
    ) -> Judged {
        let word = |t: &TokenKind| matches!(t, TokenKind::Ident(n) if words.iter().any(|w| n.eq_ignore_ascii_case(w)));
        match self.effective(position, id) {
            Effective::Variable => Judged::Variable(id.name()),
            Effective::Undeclared => Judged::Eligible,
            Effective::Token(token) if token.is_some_and(word) => Judged::Eligible,
            Effective::Token(_) | Effective::Unknown => Judged::Refused(id.name()),
        }
    }

    /// `id` at `position` is undeclared, or one zero.
    pub(super) fn longhand_zero(&self, position: (usize, usize), id: PropertyId) -> Judged {
        let zero = |t: &TokenKind| matches!(t, TokenKind::Number { value, .. } | TokenKind::Dimension { value, .. } if *value == 0.0);
        match self.effective(position, id) {
            Effective::Variable => Judged::Variable(id.name()),
            Effective::Undeclared => Judged::Eligible,
            Effective::Token(token) if token.is_some_and(zero) => Judged::Eligible,
            Effective::Token(_) | Effective::Unknown => Judged::Refused(id.name()),
        }
    }
}
