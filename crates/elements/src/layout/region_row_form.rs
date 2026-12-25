//! The row program's form (`region_row.rs`), read from styles alone: a
//! single-line flex row with no padding, border, limits or clip, whose
//! items neither grow nor carry decoration of their own and are either a
//! box of a definite size holding nothing or an auto-sized block holding
//! one text. Lengths are plain pixels; a percentage, keyword or calc is
//! outside the form.

use taffy::{
    AlignContentKeyword, AlignItemsKeyword, Display, FlexDirection, FlexWrap, Size, Style,
};

use crate::layout::layout_box::{Content, LayoutBox};

/// What the form reads of the root's style.
pub(super) struct Row {
    pub(super) size: Size<Option<f32>>,
    pub(super) gap: f32,
    pub(super) stretch: bool,
    pub(super) cross: AlignItemsKeyword,
    pub(super) justify: AlignContentKeyword,
}

impl Row {
    pub(super) fn of(root: &LayoutBox) -> Option<Self> {
        let holds_items = root.hoisted.is_empty() && !root.children.is_empty();
        Self::of_style(&root.style).filter(|_| holds_items)
    }

    /// What the form reads of a root's style, when the style is a row's
    /// in the form.
    fn of_style(style: &Style) -> Option<Self> {
        let plain = style.display == Display::Flex
            && style.flex_direction == FlexDirection::Row
            && style.flex_wrap == FlexWrap::NoWrap
            && undecorated(style);
        if !plain {
            return None;
        }
        let cross = match style.align_items.keyword {
            AlignItemsKeyword::Normal | AlignItemsKeyword::Stretch => AlignItemsKeyword::Stretch,
            keyword @ (AlignItemsKeyword::Start
            | AlignItemsKeyword::FlexStart
            | AlignItemsKeyword::End
            | AlignItemsKeyword::FlexEnd
            | AlignItemsKeyword::Center) => keyword,
            _ => return None,
        };
        let justify = match style.justify_content.keyword {
            AlignContentKeyword::Normal
            | AlignContentKeyword::Start
            | AlignContentKeyword::FlexStart => AlignContentKeyword::Start,
            AlignContentKeyword::End | AlignContentKeyword::FlexEnd => AlignContentKeyword::End,
            AlignContentKeyword::Center => AlignContentKeyword::Center,
            _ => return None,
        };
        let default: Style = Style::DEFAULT;
        let safe = style.align_items.safety == default.align_items.safety
            && style.justify_content.safety == default.justify_content.safety;
        let gap = length(style.gap.width.into_raw())?;
        let size = Size {
            width: auto_or_length(style.size.width).ok()?,
            height: auto_or_length(style.size.height).ok()?,
        };
        safe.then_some(Self {
            size,
            gap,
            stretch: cross == AlignItemsKeyword::Stretch,
            cross,
            justify,
        })
    }
}

/// What an item in the form holds: nothing, at a definite size, or one
/// text (its box's index).
pub(super) enum ItemForm {
    Fixed { main: f32, cross: f32 },
    Text(usize),
}

/// The item in `boxes[at]`, when it is in the form: a box of a definite
/// size with nothing in it, or an auto-sized block holding one text.
pub(super) fn item_form(boxes: &[LayoutBox], at: usize) -> Option<ItemForm> {
    let own = &boxes[at];
    let style = &*own.style;
    let default: Style = Style::DEFAULT;
    let plain = matches!(own.content, Content::Element(_))
        && matches!(style.display, Display::Block | Display::Flex)
        && undecorated(style)
        && own.hoisted.is_empty()
        && own.natural.is_none()
        && own.extras.is_none()
        && !own.fixed_text
        && !own.baseline_row_site
        && style.position == default.position
        && style.inset == default.inset
        && style.margin == default.margin
        && style.flex_grow == 0.0
        && style.flex_basis == default.flex_basis
        && style.align_self.is_none();
    if !plain {
        return None;
    }
    let size = (
        auto_or_length(style.size.width).ok()?,
        auto_or_length(style.size.height).ok()?,
    );
    match (size, own.children.as_slice()) {
        ((Some(main), Some(cross)), []) => Some(ItemForm::Fixed { main, cross }),
        ((None, None), &[text]) if style.display == Display::Block => {
            matches!(boxes[text].content, Content::Text(_)).then_some(ItemForm::Text(text))
        }
        _ => None,
    }
}

/// Whether a root of `style` may be a row in the form: asked of its used
/// style before any box of its members is built.
pub(crate) fn root_in_form(style: &Style) -> bool {
    Row::of_style(style).is_some()
}

/// Whether the root in `boxes[0]`, its members' boxes after it, is a row
/// in the form, read from styles alone (no text is measured).
pub(crate) fn in_form(boxes: &[LayoutBox]) -> bool {
    let root = &boxes[0];
    Row::of(root).is_some()
        && root
            .children
            .iter()
            .all(|&at| item_form(boxes, at).is_some())
}

/// Whether `style` has no padding, border, limits, ratio, clip or
/// containment, and sizes itself as the default does.
fn undecorated(style: &Style) -> bool {
    let default: Style = Style::DEFAULT;
    style.padding == default.padding
        && style.border == default.border
        && style.min_size == default.min_size
        && style.max_size == default.max_size
        && style.aspect_ratio.is_none()
        && style.overflow == default.overflow
        && style.contain == default.contain
        && style.direction == default.direction
        && !style.item_is_table
        && !style.item_is_replaced
}

/// A dimension that is neither auto nor a plain length: a percentage, a
/// keyword, a calc.
struct NotPlain;

/// `dimension` as `None` when auto and its pixels when a plain length.
fn auto_or_length(dimension: taffy::Dimension) -> Result<Option<f32>, NotPlain> {
    if dimension.is_auto() {
        return Ok(None);
    }
    length(dimension.into_raw()).map(Some).ok_or(NotPlain)
}

/// `raw` in pixels when it is a plain length.
fn length(raw: taffy::CompactLength) -> Option<f32> {
    (raw.tag() == taffy::CompactLength::LENGTH_TAG).then(|| raw.value())
}
