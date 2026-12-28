//! Whether a template element is a centred text by its declared style,
//! as the row program takes one (`elements/src/layout/region_row_form.rs`
//! `item_form`, `centres`): a flex item of a definite size in pixels,
//! with no padding or border, that centres its content along and across
//! it. With the pill (`region_pill.rs`) it is where a rounded member may
//! stand (`region_judge.rs` `region_member`). A hint only: the run-time
//! form decides, and refuses what is not read here (a `style:` binding
//! of one of these longhands, an inherited `direction: rtl`, more than
//! one text in the element); each costs the cell a refused guard build
//! at each of its box builds, and changes no layout, paint or hit.

use vapors_css::property::longhands::{
    ALIGN_ITEMS, ALIGN_SELF, ASPECT_RATIO, BORDER_BOTTOM_STYLE, BORDER_LEFT_STYLE,
    BORDER_RIGHT_STYLE, BORDER_TOP_STYLE, DISPLAY, FLEX_BASIS, FLEX_DIRECTION, FLEX_GROW,
    FLEX_WRAP, HEIGHT, JUSTIFY_CONTENT, MARGIN_BOTTOM, MARGIN_LEFT, MARGIN_RIGHT, MARGIN_TOP,
    MAX_HEIGHT, MAX_WIDTH, MIN_HEIGHT, MIN_WIDTH, PADDING_BOTTOM, PADDING_LEFT, PADDING_RIGHT,
    PADDING_TOP, WIDTH,
};

use super::key_winners::Winners;
use super::region_judge::Judged;
use super::region_unmatched::Effective;

impl Winners<'_> {
    /// Whether the element at `position`, a child of the flex row at
    /// `parent`, is a centred text: a single-line flex row of a width
    /// and a height in pixels that declares `align-items: center` and
    /// `justify-content: center`, and is a bare item.
    pub(super) fn centred_text(&self, position: (usize, usize), parent: (usize, usize)) -> bool {
        let declared = |at, id| !matches!(self.effective(at, id), Effective::Undeclared);
        let is = |at, id, words: &[&str]| {
            declared(at, id) && self.longhand_keyword(at, id, words) == Judged::Eligible
        };
        let unset_or =
            |id, words: &[&str]| self.longhand_keyword(position, id, words) == Judged::Eligible;
        is(parent, DISPLAY, &["flex", "inline-flex"])
            && is(position, DISPLAY, &["flex"])
            && is(position, ALIGN_ITEMS, &["center"])
            && is(position, JUSTIFY_CONTENT, &["center"])
            && unset_or(FLEX_DIRECTION, &["row"])
            && unset_or(FLEX_WRAP, &["nowrap"])
            && self.pixels(position, WIDTH)
            && self.pixels(position, HEIGHT)
            && self.bare_item(position)
    }

    /// Whether the element at `position` declares no border, padding,
    /// margin, limit, ratio or alignment of its own, and neither grows
    /// nor has a basis: `flex: none` (no growth, an auto basis) is the
    /// one `flex` shorthand read, each of its longhands winning with
    /// the token `none`.
    fn bare_item(&self, position: (usize, usize)) -> bool {
        let unset = |id| matches!(self.effective(position, id), Effective::Undeclared);
        let zero = |id| self.longhand_zero(position, id) == Judged::Eligible;
        let word =
            |id, words: &[&str]| self.longhand_keyword(position, id, words) == Judged::Eligible;
        let borders = [
            BORDER_TOP_STYLE,
            BORDER_RIGHT_STYLE,
            BORDER_BOTTOM_STYLE,
            BORDER_LEFT_STYLE,
        ];
        let spaces = [
            MARGIN_TOP,
            MARGIN_RIGHT,
            MARGIN_BOTTOM,
            MARGIN_LEFT,
            PADDING_TOP,
            PADDING_RIGHT,
            PADDING_BOTTOM,
            PADDING_LEFT,
        ];
        let limits = [MIN_WIDTH, MIN_HEIGHT, MAX_WIDTH, MAX_HEIGHT, ASPECT_RATIO];
        borders.into_iter().all(|id| word(id, &["none"]))
            && spaces.into_iter().all(zero)
            && limits.into_iter().all(unset)
            && unset(ALIGN_SELF)
            && (zero(FLEX_GROW) || word(FLEX_GROW, &["none"]))
            && word(FLEX_BASIS, &["auto", "none"])
    }
}
