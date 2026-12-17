//! One element's used style: everything layout, text and paint read,
//! or every refusal its computed style earns.

use vapors_css::cascade::ComputedStyle;
use vapors_css::property::longhands::{
    BACKGROUND_COLOR, CURSOR, DISPLAY, PLACEHOLDER_COLOR, Z_INDEX,
};
use vapors_scene::Color;

use super::box_style;
use super::cursor::{Cursor, cursor};
use super::decoration::{Decoration, decoration};
use super::honoured_check::check_honoured;
use super::inline;
use super::text_style::{TextStyle, color, text_style};
use super::values::{Reader, Refusal, Styles};

/// What the element's computed style means to layout, text and paint.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Used {
    /// Shared with the box of every element styled alike
    /// (`LayoutBox::style`).
    pub(crate) layout: std::rc::Rc<taffy::Style>,
    pub(crate) text: TextStyle,
    pub(crate) background: Color,
    pub(crate) decoration: Decoration,
    pub(crate) cursor: Cursor,
    /// `visibility: visible`; `hidden` and `collapse` paint nothing of
    /// the element's own and do not take the pointer.
    pub(crate) visible: bool,
    /// `pointer-events: auto`.
    pub(crate) takes_pointer: bool,
    /// `display: inline`: its text joins its parent's inline run.
    pub(crate) inline: bool,
    /// `z-index` where it applies (a positioned box, or a flex or grid
    /// item), `None` for auto and where it does not.
    pub(crate) z_index: Option<i32>,
    /// `::placeholder { color }` (`-vapors-placeholder-color`): an empty
    /// text or number field's placeholder is painted in it.
    pub(crate) placeholder: Color,
    /// `accent-color`, `None` for `auto` (a switch's checked track).
    pub(crate) accent: Option<Color>,
    /// `appearance`: with `none` a checkbox draws no mark and a switch
    /// no track or knob (`appearance.rs`).
    pub(crate) appearance: super::Appearance,
    /// How its thumb is drawn, when it scrolls.
    pub(crate) scrollbar: super::Scrollbar,
    /// How its track and thumb are drawn, when it is a range (3-E3a).
    pub(crate) parts: super::Parts,
    /// `fill`, `stroke` and `stroke-width`, which an svg's paths read.
    pub(crate) svg: super::SvgPaint,
}

/// What a used style depends on besides the element's computed styles.
#[allow(clippy::struct_excessive_bools)] // independent facts about the element's place
pub(crate) struct Context<'a> {
    /// Every property at its initial value.
    pub(crate) initial: &'a ComputedStyle,
    /// The parent is a flex or grid container, which blockifies it, or
    /// `display: none` (`restyle_pass::blockifies`).
    pub(crate) flex_item: bool,
    /// The parent is an inline element.
    pub(crate) in_inline: bool,
    /// The element's `overflow` belongs to the viewport
    /// (`overflow::to_viewport`).
    pub(crate) to_viewport: bool,
    /// Device pixels per CSS pixel, for border widths.
    pub(crate) scale: f32,
    /// The element is an `input type=number` or a text field, which
    /// needs a width of its own (3-E3c, E6a).
    pub(crate) text_like_field: bool,
    /// Of those, an `input type=number`, whose text does not scroll.
    pub(crate) number_field: bool,
    /// The element is a `gpu-surface` (docs/gpu-surface.md).
    pub(crate) surface: bool,
    /// The element is an `input type=range`, which refuses
    /// `appearance: none`.
    pub(crate) range: bool,
}

impl Context<'_> {
    /// The facts about the element's place as bits, for the used-style
    /// table's key (`used_share`).
    pub(crate) fn bits(&self) -> u8 {
        // every field named, so a fact added to `Context` fails to
        // compile here until it is in the key; one `Kept` fixes these two
        let Context {
            initial: _,
            scale: _,
            flex_item,
            in_inline,
            text_like_field,
            number_field,
            surface,
            to_viewport,
            range,
        } = self;
        let facts: [&bool; FACTS] = [
            flex_item,
            in_inline,
            text_like_field,
            number_field,
            surface,
            to_viewport,
            range,
        ];
        facts
            .iter()
            .enumerate()
            .fold(0, |bits, (at, &&fact)| bits | (u8::from(fact) << at))
    }
}

/// How many facts `Context::bits` holds, one bit each.
const FACTS: usize = 7;
// a fact past the key's width fails the build here, not a share at run time
const _: () = assert!(FACTS <= u8::BITS as usize, "widen Context::bits's key");

/// The used style of an element whose computed styles (its own and its
/// parent's) are `styles`.
pub(crate) fn used(styles: Styles<'_>, context: &Context<'_>) -> Result<Used, Vec<Refusal>> {
    let mut reader = Reader::new(styles);
    let text = text_style(&mut reader);
    let decoration = decoration(&mut reader, context.scale, text.color);
    let mut layout = box_style(&mut reader, context.flex_item, decoration.border);
    let inline = inline::is_inline(&mut reader, context.flex_item);
    if inline {
        inline::refuse_box_edges(&mut reader, &layout);
    } else if context.in_inline && layout.display != taffy::Display::None {
        reader.refuse(DISPLAY, inline::BLOCK_IN_INLINE.to_owned());
    }
    if context.text_like_field {
        refuse_field_auto_width(&mut reader, &layout);
    }
    if context.surface {
        super::surface::refuse(&mut reader, &layout, &decoration, inline);
    }
    let text_field = context.text_like_field && !context.number_field;
    if text_field {
        super::overflow::scroll_field_text(&mut layout);
    }
    super::overflow::refuse_rounded_clip(&mut reader, &layout, &decoration, text_field);
    super::overflow::refuse_viewport_scroll(&mut reader, &layout, context.to_viewport);
    super::overflow::refuse_scrolling_field(&mut reader, &layout, context.number_field);
    let mut result = Used {
        parts: super::parts::DEFAULT,
        z_index: applied_z_index(&mut reader, &layout, context.flex_item),
        scrollbar: super::scrollbar::scrollbar(&mut reader),
        accent: super::accent::accent(&mut reader),
        appearance: super::appearance::appearance(&mut reader, context.range),
        placeholder: reader.read(PLACEHOLDER_COLOR, color, Color::default()),
        layout: std::rc::Rc::new(layout),
        inline,
        text,
        background: reader.read(BACKGROUND_COLOR, color, Color::default()),
        decoration,
        cursor: reader.read(CURSOR, cursor, Cursor::Default),
        svg: super::svg_paint_style::svg_paint(&mut reader, text.color),
        visible: super::values::visible(&mut reader),
        takes_pointer: super::values::takes_pointer(&mut reader),
    };
    let mut refusals = check_honoured(styles, context.initial);
    refusals.extend(reader.refusals);
    let parts = super::parts::parts(styles, &mut refusals);
    result.parts = parts;
    if refusals.is_empty() {
        Ok(result)
    } else {
        Err(refusals)
    }
}

/// Refuses a number or text field whose width is `auto`.
fn refuse_field_auto_width(reader: &mut Reader<'_>, layout: &taffy::Style) {
    // pushed directly: `Reader::refuse` leaves an undeclared value to
    // its declarer, and `auto` here is nobody's declaration
    if layout.size.width == taffy::Dimension::auto() {
        reader.refusals.push(Refusal {
            property: "width",
            value: "auto".to_owned(),
            reason: "is `auto` on a number or text field; vapors does not model Chromium's default width (its font and, for a number, spin button), so give it a width, such as `width: 6em`".to_owned(),
            declared: None,
        });
    }
}

impl Used {
    /// `appearance: auto`: a checkbox draws its mark, a switch its track
    /// and knob (`appearance.rs`).
    pub(crate) fn native(&self) -> bool {
        self.appearance == super::Appearance::Auto
    }

    /// `overflow` is `hidden` or `clip`: descendants are cut off at the
    /// padding box.
    pub(crate) fn clips(&self) -> bool {
        super::overflow::clips(&self.layout)
    }

    /// The first field in which `self` and `other` differ, for the
    /// used-style oracle (`restyle_used`).
    pub(crate) fn differing_field(&self, other: &Self) -> Option<&'static str> {
        // every field named, so a field added to `Used` fails to compile
        // here until the oracle compares it
        let Used {
            layout,
            text,
            background,
            decoration,
            cursor,
            visible,
            takes_pointer,
            inline,
            z_index,
            scrollbar,
            accent,
            appearance,
            placeholder,
            parts,
            svg,
        } = self;
        [
            ("layout", *layout == other.layout),
            ("text", *text == other.text),
            ("background", *background == other.background),
            ("decoration", *decoration == other.decoration),
            ("cursor", *cursor == other.cursor),
            ("visible", *visible == other.visible),
            ("takes_pointer", *takes_pointer == other.takes_pointer),
            ("inline", *inline == other.inline),
            ("z_index", *z_index == other.z_index),
            ("scrollbar", *scrollbar == other.scrollbar),
            ("accent", *accent == other.accent),
            ("appearance", *appearance == other.appearance),
            ("placeholder", *placeholder == other.placeholder),
            ("parts", *parts == other.parts),
            ("svg", *svg == other.svg),
        ]
        .into_iter()
        .find(|(_, same)| !same)
        .map(|(field, _)| field)
    }

    /// `overflow` is `scroll` or `auto`: a scroll container.
    pub(crate) fn scrolls(&self) -> bool {
        super::overflow::scrolls(&self.layout)
    }
}

/// CSS 2 9.9.1 gives `z-index` to positioned boxes; CSS Flexbox 4.3
/// and Grid 9 give it to their items too, positioned or not.
fn applied_z_index(reader: &mut Reader<'_>, layout: &taffy::Style, item: bool) -> Option<i32> {
    let z = reader.read(Z_INDEX, z_index, None);
    z.filter(|_| item || layout.position != taffy::Position::Static)
}

fn z_index(value: &vapors_css::value::Value) -> Result<Option<i32>, String> {
    match value {
        vapors_css::value::Value::Keyword(k) if k == "auto" => Ok(None),
        vapors_css::value::Value::Integer(n) => i32::try_from(*n)
            .map(Some)
            .map_err(|_| "is outside the range of a 32-bit integer".to_owned()),
        _ => Err(super::values::shape("`auto` or an integer")),
    }
}
