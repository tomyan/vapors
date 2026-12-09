//! A box: what it is, its Taffy style and children, and what layout and
//! paint keep on it.

use taffy::{Cache, Layout, Style};
use vapors_dom::NodeId;

use super::asked::Asked;
use super::inline::InlineRun;

/// What a box is.
#[derive(PartialEq)]
pub(crate) enum Content {
    /// An element's box; its children are boxes too.
    Element(NodeId),
    /// An anonymous box holding an inline run.
    Text(InlineRun),
    /// A slot whose box is gone (`slots`); no box's child.
    Vacant,
}

#[allow(clippy::struct_excessive_bools)] // independent facts about one box, each read by paint
/// One box: its content, Taffy style, children, and Taffy's results.
pub(crate) struct LayoutBox {
    pub(crate) content: Content,
    pub(crate) style: Style,
    pub(crate) children: Vec<usize>,
    pub(crate) cache: Cache,
    pub(crate) layout: Layout,
    /// The distinct ways Taffy asked this box for its layout since its
    /// cache was last cleared, the ones its parent's cached layouts
    /// rest on: what a rebuilt box in its slot is asked in isolation
    /// (`isolated.rs`). Lent with the cache.
    pub(crate) asked: Vec<Asked>,
    /// Whether the box was asked more ways than it records
    /// (`tree_cache.rs` `ASKED_LIMIT`): `asked` is empty and stays so
    /// until the cache is cleared, and a rebuilt box in its slot is
    /// not compared.
    pub(crate) asked_overflowed: bool,
    /// The out-of-flow (absolute and fixed) boxes this box is the
    /// containing block of, as Taffy hoists them; their layouts are
    /// relative to this box.
    pub(crate) hoisted: Vec<usize>,
    /// The natural size of the image an `img` shows, CSS px; a kept
    /// layout is lent only to a box with the same.
    pub(crate) natural: Option<[f32; 2]>,
    /// The image an `img` shows, for paint.
    pub(crate) image: Option<std::rc::Rc<vapors_scene::RgbaImage>>,
    /// The icon an `svg` draws, for paint.
    pub(crate) icon: Option<std::rc::Rc<vapors_text::Icon>>,
    /// What an svg on the shapes route draws (`svg_shapes`).
    pub(crate) svg_shapes: Option<std::rc::Rc<crate::svg_shapes::SvgShapes>>,
    /// The name of the renderer a `gpu-surface` shows, for paint.
    pub(crate) surface: Option<std::rc::Rc<str>>,
    /// The numbers of an `input type=range`, for paint (3-E3a).
    pub(crate) range: Option<crate::range::Range>,
    /// Whether an `input type=checkbox` is checked, for paint (3-E3b).
    pub(crate) checked: Option<bool>,
    /// Whether that checkbox is a switch (`switch.rs`).
    pub(crate) switch: bool,
    /// Whether the element is a text or number field (E6a, 3-E3c).
    pub(crate) text_field: bool,
    /// The placeholder an empty text or number field shows, for paint
    /// (`placeholder.rs`).
    pub(crate) placeholder: Option<String>,
    /// On a text or number field's run (its text), the field: paint
    /// keeps the field's text origin from this box, in the field's
    /// scroll frame when it scrolls (entry 44).
    pub(crate) run_of_field: Option<NodeId>,
    /// On a focused field's run, its caret and selection, for paint.
    pub(crate) text_marks: Option<crate::text_marks::TextMarks>,
    /// Whether the box was kept from the last update rather than built
    /// in this one: only a kept box's kept paint may stay in place
    /// (`kept_box.rs`).
    pub(crate) kept: bool,
    pub(crate) fixed_text: bool,
    pub(super) baseline_row_site: bool,
    /// Whether an answer since the last cache clear skipped the label subtrees.
    pub(super) baseline_row_reused: bool,
    pub(super) baseline_row: Option<Box<super::baseline_row::Proof>>,
}

impl LayoutBox {
    pub(crate) fn new(content: Content, style: Style) -> Self {
        Self {
            content,
            style,
            children: Vec::new(),
            cache: Cache::new(),
            layout: Layout::with_order(0),
            asked: Vec::new(),
            asked_overflowed: false,
            hoisted: Vec::new(),
            natural: None,
            image: None,
            icon: None,
            svg_shapes: None,
            surface: None,
            range: None,
            checked: None,
            switch: false,
            text_field: false,
            placeholder: None,
            run_of_field: None,
            text_marks: None,
            kept: false,
            fixed_text: false,
            baseline_row_site: false,
            baseline_row_reused: false,
            baseline_row: None,
        }
    }

    /// The element of the box in `slot`, this box; none for a text box.
    /// Panics on a vacant slot, which no walk from the root reaches.
    pub(crate) fn element_in(&self, slot: usize) -> Option<NodeId> {
        match self.content {
            Content::Element(node) => Some(node),
            Content::Text(_) => None,
            Content::Vacant => unreachable!("slot {slot} is vacant, and no box's child"),
        }
    }

    /// What a vacant slot holds.
    pub(crate) fn vacant() -> Self {
        Self::new(Content::Vacant, Style::default())
    }

    /// A box showing an image of `natural` size (CSS px), when it has
    /// one: a replaced box, which Taffy does not stretch, measured from its
    /// natural size and its limits (`replaced::size`). A checkbox has a
    /// natural size too but is not replaced: as a flex item it stretches
    /// across the line, as Chromium lays one out (`fixtures/checkbox`).
    pub(crate) fn replaced(
        content: Content,
        mut style: Style,
        (natural, image): (
            Option<[f32; 2]>,
            Option<std::rc::Rc<vapors_scene::RgbaImage>>,
        ),
        stretches: bool,
    ) -> Self {
        if natural.is_some() && !stretches {
            style.item_is_replaced = true;
        }
        Self {
            natural,
            image,
            ..Self::new(content, style)
        }
    }
}
