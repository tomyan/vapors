//! The row program's form (`region_row.rs`), read from styles alone: a
//! single-line flex row with no padding, border, limits or clip, whose
//! items neither grow nor carry decoration of their own and are a box of
//! a definite size holding nothing, an auto-sized block holding one
//! text, a pill (a flex item of a definite height, with padding, its one
//! text centred across it), or a centred text: a flex item of a definite
//! size whose one text is centred both ways. Lengths are plain pixels; a percentage,
//! keyword or calc is outside the form.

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
/// text (its box's index), alone, in a pill or centred in a box of a
/// definite size.
pub(super) enum ItemForm {
    Fixed {
        main: f32,
        cross: f32,
    },
    Text(usize),
    Pill(Pill),
    /// A flex item of a definite size, unpadded, whose one text (its
    /// box index) is centred along and across it.
    Centred {
        text: usize,
        main: f32,
        cross: f32,
    },
}

/// A flex item of a definite height whose one text is centred across
/// it, inside padding: its text's box, its padding (left, right, top,
/// bottom) and its content box's height.
#[derive(Clone, Copy)]
pub(super) struct Pill {
    pub(super) text: usize,
    pub(super) padding: [f32; 4],
    pub(super) content: f32,
}

/// The item in `boxes[at]`, when it is in the form: a box of a definite
/// size with nothing in it, an auto-sized block holding one text, a pill,
/// or a centred text.
pub(super) fn item_form(boxes: &[LayoutBox], at: usize) -> Option<ItemForm> {
    let own = &boxes[at];
    let style = &*own.style;
    let default: Style = Style::DEFAULT;
    let plain = matches!(own.content, Content::Element(_))
        && matches!(style.display, Display::Block | Display::Flex)
        && unlimited(style)
        && own.hoisted.is_empty()
        && own.natural.is_none()
        && own.extras.is_none()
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
    let holds_text = |text: usize| matches!(boxes[text].content, Content::Text(_));
    let unpadded = style.padding == default.padding && style.border == default.border;
    if let ((Some(main), Some(cross)), &[text]) = (size, own.children.as_slice())
        && unpadded
        && holds_text(text)
        && centres(style)
    {
        return Some(ItemForm::Centred { text, main, cross });
    }
    // a fixed-text box (`fixed_text.rs`) of a definite size holds one
    // text: the centred text is the one form it can take
    if own.fixed_text {
        return None;
    }
    match (size, own.children.as_slice()) {
        ((Some(main), Some(cross)), []) if unpadded => Some(ItemForm::Fixed { main, cross }),
        ((None, None), &[text]) if unpadded && style.display == Display::Block => {
            holds_text(text).then_some(ItemForm::Text(text))
        }
        ((None, Some(height)), &[text]) if holds_text(text) => {
            pill(style, text, height).map(ItemForm::Pill)
        }
        _ => None,
    }
}

/// Whether `style` is a single-line flex row that centres its items
/// along and across it, each alignment with the default overflow safety.
fn centres(style: &Style) -> bool {
    let default: Style = Style::DEFAULT;
    style.display == Display::Flex
        && style.flex_direction == FlexDirection::Row
        && style.flex_wrap == FlexWrap::NoWrap
        && style.align_items.keyword == AlignItemsKeyword::Center
        && style.align_items.safety == default.align_items.safety
        && style.justify_content.keyword == AlignContentKeyword::Center
        && style.justify_content.safety == default.justify_content.safety
}

/// The pill a flex item styled `style`, `height` high, makes of its one
/// text: a single-line row that starts its text at its main start and
/// centres it across, with no border and plain padding no taller than
/// its height.
fn pill(style: &Style, text: usize, height: f32) -> Option<Pill> {
    let default: Style = Style::DEFAULT;
    let centres = style.display == Display::Flex
        && style.flex_direction == FlexDirection::Row
        && style.flex_wrap == FlexWrap::NoWrap
        && style.align_items.keyword == AlignItemsKeyword::Center
        && style.align_items.safety == default.align_items.safety
        && style.justify_content == default.justify_content
        && style.border == default.border;
    if !centres {
        return None;
    }
    let sides = style.padding;
    let padding = [
        length(sides.left.into_raw())?,
        length(sides.right.into_raw())?,
        length(sides.top.into_raw())?,
        length(sides.bottom.into_raw())?,
    ];
    let content = match style.box_sizing {
        taffy::BoxSizing::ContentBox => height,
        taffy::BoxSizing::BorderBox => height - padding[2] - padding[3],
    };
    (content >= 0.0).then_some(Pill {
        text,
        padding,
        content,
    })
}

/// Whether a root of `style` may be a row in the form: asked of its used
/// style before any box of its members is built.
pub(crate) fn root_in_form(style: &Style) -> bool {
    Row::of_style(style).is_some()
}

/// Whether the root in `boxes[0]`, its members' boxes after it, is a row
/// in the form, read from styles alone (no text is measured).
pub(crate) fn in_form(boxes: &[LayoutBox]) -> bool {
    in_form_at(boxes, 0)
}

/// Whether the root in `boxes[root]` is a row in the form, its items
/// its children wherever they are in `boxes`.
pub(crate) fn in_form_at(boxes: &[LayoutBox], root: usize) -> bool {
    let root = &boxes[root];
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
    style.padding == default.padding && style.border == default.border && unlimited(style)
}

/// Whether `style` has no limits, ratio, clip or containment, and sizes
/// itself as the default does, whatever its padding and border.
fn unlimited(style: &Style) -> bool {
    let default: Style = Style::DEFAULT;
    style.min_size == default.min_size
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
