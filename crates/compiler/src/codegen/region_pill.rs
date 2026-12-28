//! Whether a template element is a pill by its declared style, as the
//! row program takes one (`elements/src/layout/region_row_form.rs`
//! `item_form`, `pill`): where a rounded member may stand
//! (`region_judge.rs` `region_member`). A hint only: the run-time form
//! decides, and refuses what is not read here: a height under its
//! vertical padding, an inherited `direction: rtl` (the form takes the
//! default direction alone, and no mark reads `direction`: a square
//! cell on such a page is marked and refused too, by its root's style
//! before a member is built, where a pill's cell is refused after its
//! members' boxes are built), and a
//! `style:` binding of one of these longhands. Each condition the form
//! refuses and this passes costs the cell a refused guard build at
//! each of its box builds, and changes no layout, paint or hit.

use vapors_css::analysis::{Constancy, Winner};
use vapors_css::ast::ComponentValue;
use vapors_css::property::PropertyId;
use vapors_css::property::longhands::{
    ALIGN_ITEMS, ALIGN_SELF, ASPECT_RATIO, BORDER_BOTTOM_STYLE, BORDER_LEFT_STYLE,
    BORDER_RIGHT_STYLE, BORDER_TOP_STYLE, DISPLAY, FLEX_BASIS, FLEX_DIRECTION, FLEX_GROW,
    FLEX_WRAP, HEIGHT, JUSTIFY_CONTENT, MARGIN_BOTTOM, MARGIN_LEFT, MARGIN_RIGHT, MARGIN_TOP,
    MAX_HEIGHT, MAX_WIDTH, MIN_HEIGHT, MIN_WIDTH, PADDING_BOTTOM, PADDING_LEFT, PADDING_RIGHT,
    PADDING_TOP, WIDTH,
};
use vapors_css::token::TokenKind;

use super::key_winners::Winners;
use super::region_judge::Judged;
use super::region_unmatched::Effective;

impl Winners<'_> {
    /// Whether the element at `position`, a child of the flex row at
    /// `parent`, is a pill: a single-line flex row of an auto width and
    /// a definite height, no border, that starts its content at its
    /// main start (no `justify-content` declared: the form takes the
    /// default alone) and centres it across, and is a plain item.
    pub(super) fn pill(&self, position: (usize, usize), parent: (usize, usize)) -> bool {
        let declared = |at, id| !matches!(self.effective(at, id), Effective::Undeclared);
        let is = |at, id, words: &[&str]| {
            declared(at, id) && self.longhand_keyword(at, id, words) == Judged::Eligible
        };
        let unset_or =
            |id, words: &[&str]| self.longhand_keyword(position, id, words) == Judged::Eligible;
        let borders = [
            BORDER_TOP_STYLE,
            BORDER_RIGHT_STYLE,
            BORDER_BOTTOM_STYLE,
            BORDER_LEFT_STYLE,
        ];
        is(parent, DISPLAY, &["flex", "inline-flex"])
            && is(position, DISPLAY, &["flex"])
            && is(position, ALIGN_ITEMS, &["center"])
            && !declared(position, JUSTIFY_CONTENT)
            && unset_or(FLEX_DIRECTION, &["row"])
            && unset_or(FLEX_WRAP, &["nowrap"])
            && unset_or(WIDTH, &["auto"])
            && self.pixels(position, HEIGHT)
            && borders.into_iter().all(|id| unset_or(id, &["none"]))
            && self.plain_item(position)
    }

    /// Whether the element at `position` declares nothing a row program
    /// item may not have: no growth, margin, limit, ratio, basis or
    /// alignment of its own, and padding in pixels alone.
    fn plain_item(&self, position: (usize, usize)) -> bool {
        let unset = |id| matches!(self.effective(position, id), Effective::Undeclared);
        let zero = |id| self.longhand_zero(position, id) == Judged::Eligible;
        let margins = [MARGIN_TOP, MARGIN_RIGHT, MARGIN_BOTTOM, MARGIN_LEFT];
        let paddings = [PADDING_TOP, PADDING_RIGHT, PADDING_BOTTOM, PADDING_LEFT];
        let limits = [MIN_WIDTH, MIN_HEIGHT, MAX_WIDTH, MAX_HEIGHT, ASPECT_RATIO];
        zero(FLEX_GROW)
            && margins.into_iter().all(zero)
            && limits.into_iter().all(unset)
            && unset(FLEX_BASIS)
            && unset(ALIGN_SELF)
            && paddings.into_iter().all(|id| self.in_pixels(position, id))
    }

    /// Whether `id` at `position` is undeclared, or set by one
    /// declaration that holds lengths in pixels and zeros alone: a
    /// shorthand's values are not told apart by longhand, so each must
    /// be one.
    fn in_pixels(&self, position: (usize, usize), id: PropertyId) -> bool {
        let constant = Constancy::Constant;
        match self.winner(position, id) {
            Some(Winner::Undeclared { value }) => *value == constant,
            Some(Winner::Constant { place, value }) if *value == constant => self
                .place_values(place)
                .is_some_and(|values| values.iter().all(pixels_or_zero)),
            _ => false,
        }
    }

    /// Whether `id` at `position` is one length in pixels.
    pub(super) fn pixels(&self, position: (usize, usize), id: PropertyId) -> bool {
        matches!(self.effective(position, id), Effective::Token(token) if token.is_some_and(px))
    }
}

/// Whether `token` is a length in pixels.
fn px(token: &TokenKind) -> bool {
    matches!(token, TokenKind::Dimension { unit, .. } if unit.eq_ignore_ascii_case("px"))
}

/// Whether `value` is a length in pixels, a zero, or the space between two.
fn pixels_or_zero(value: &ComponentValue) -> bool {
    let ComponentValue::Token(token) = value else {
        return false;
    };
    let zero = matches!(token.kind, TokenKind::Number { value, .. } if value == 0.0);
    zero || px(&token.kind) || matches!(token.kind, TokenKind::Whitespace)
}
