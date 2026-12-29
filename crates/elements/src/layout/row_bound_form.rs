//! The form a row bound reads, and what it refuses: block and
//! single-line row flex containers; heights auto or in pixels; an
//! absolute box whose parent is its containing block. Refused: a clip or
//! scroll container below the row, an outline or shadow, a grid, a
//! column or wrapping flex container, baseline alignment, an inline
//! element, a replaced element or form control, `position: fixed` or
//! `sticky`, and any element another reader finds by its box: a link, a
//! section or an element with a `role` (the accessibility tree,
//! `a11y_tree.rs`) and an element with `tabindex` (a press's focus
//! target, `focus.rs` `focusable`); and the root of an instance whose
//! members have no node (`instance.rs`), which are not its children in
//! the arena: the bound reads its members from its template instead
//! (`member_in_form`), and refuses a member outside the same form.

use taffy::{AlignItemsKeyword, Display, FlexDirection, FlexWrap, Position, Style};
use vapors_dom::NodeId;
use vapors_dom::instance::{Create, TemplateElement};

use super::Refused;
use super::shape::Align;
use crate::arena::Arena;
use crate::dom_keyed::instance::Instance;
use crate::style::Used;

/// Refuses `node` when its tag, attributes or style are outside the form;
/// the node-free instance rooted at it, if it is one, whose members the
/// bound reads from its template.
pub(super) fn in_form<'a>(
    arena: &'a Arena,
    node: NodeId,
    used: &Used,
    row: bool,
) -> Result<Option<&'a Instance>, Refused> {
    let found = arena.get(node, "row_bound");
    let element = found.element().ok_or("a node that is not an element")?;
    if !PLAIN_TAGS.contains(&&*element.tag) {
        return Err("an element that may be replaced or a control");
    }
    if element.attributes.contains_key("role") {
        return Err("an element with an accessibility role");
    }
    if element.attributes.contains_key("tabindex") {
        return Err("an element that can take focus");
    }
    style_in_form(used, row)?;
    Ok(found.node_free_instance())
}

/// Refuses a node-free instance's template element outside the form,
/// as `in_form` refuses a node: its tag and its fixed attributes are its
/// key's (a member's attributes change only by its toggles and bound
/// styles, which reach the form through its used style). A baseline
/// text row is refused: it is not laid out here as the mount lays it
/// out. A member the compiler marks a region root is read as any
/// other: a node-free root stands as one region and builds each member
/// as the template's box, the mark unused (`instance.rs`
/// `mount_instance`, `boxes_instance.rs`).
pub(super) fn member_in_form(element: &TemplateElement, used: &Used) -> Result<(), Refused> {
    if element.create == Create::BaselineRow {
        return Err("a node-free member that is a baseline text row");
    }
    let key = element.key;
    if !PLAIN_TAGS.contains(&key.tag) {
        return Err("an element that may be replaced or a control");
    }
    let named = |name: &str| key.attributes.iter().any(|(at, _)| *at == name);
    if named("role") {
        return Err("an element with an accessibility role");
    }
    if named("tabindex") {
        return Err("an element that can take focus");
    }
    style_in_form(used, false)
}

/// Refuses a style outside the form; `row` is the row itself, which may
/// clip and may not scroll. Inlined into both callers, as it was into
/// `in_form` alone.
#[inline]
fn style_in_form(used: &Used, row: bool) -> Result<(), Refused> {
    let style = &*used.layout;
    let clips = style.overflow.x != taffy::Overflow::Visible
        || style.overflow.y != taffy::Overflow::Visible;
    if !row && (used.scrolls() || clips) {
        return Err("a clip or scroll container below the row");
    }
    // a scroll container's range is read from its child boxes (`scroll.rs`)
    if row && used.scrolls() {
        return Err("a row that scrolls");
    }
    if row {
        // a row laid out by itself (`row_record.rs`) stands in a space
        // its own width, not the list's: a share of it would differ
        super::edges::border(style.padding.left)?;
        super::edges::border(style.padding.right)?;
    }
    if used.decoration.outline.is_some() || !used.decoration.shadows.is_empty() {
        return Err("an outline or a shadow");
    }
    if used.inline {
        return Err("an inline element");
    }
    match style.display {
        Display::Block => {}
        Display::Flex => flex_in_form(style)?,
        _ => return Err("a display that is not block or flex"),
    }
    if !style.min_size.height.is_auto()
        || !style.max_size.height.is_auto()
        || style.aspect_ratio.is_some()
    {
        return Err("a height limit or an aspect ratio");
    }
    match style.position {
        Position::Static | Position::Absolute => Ok(()),
        Position::Relative if no_inset(style) => Ok(()),
        Position::Relative => Err("a relative box moved by an inset"),
        Position::Fixed | Position::Sticky => Err("a fixed or sticky box"),
    }
}

/// Tags whose boxes hold only their children: no image, svg, canvas,
/// surface or form control.
const PLAIN_TAGS: [&str; 20] = [
    "div", "span", "p", "article", "header", "footer", "main", "nav", "aside", "ul", "ol", "li",
    "strong", "em", "b", "i", "h1", "h2", "h3", "h4",
];

/// Whether every inset of `style` is auto.
pub(crate) fn no_inset(style: &Style) -> bool {
    let inset = &style.inset;
    inset.top.is_auto() && inset.bottom.is_auto() && inset.left.is_auto() && inset.right.is_auto()
}

fn flex_in_form(style: &Style) -> Result<(), Refused> {
    let row = matches!(
        style.flex_direction,
        FlexDirection::Row | FlexDirection::RowReverse
    );
    if !row || style.flex_wrap != FlexWrap::NoWrap {
        return Err("a column or wrapping flex container");
    }
    Ok(())
}

/// How a flex row styled `parent` aligns an item styled `item` (`None`
/// for an anonymous text box) on its cross axis.
pub(super) fn align_of(item: Option<&Style>, parent: &Style) -> Result<Align, Refused> {
    let own = item.and_then(|item| item.align_self);
    let align = own.unwrap_or(parent.align_items);
    if align.safety != taffy::AlignItems::NORMAL.safety {
        return Err("a safe or unsafe alignment");
    }
    match align.keyword {
        AlignItemsKeyword::Normal | AlignItemsKeyword::Stretch => Ok(Align::Stretch),
        AlignItemsKeyword::Start | AlignItemsKeyword::FlexStart => Ok(Align::Start),
        AlignItemsKeyword::End | AlignItemsKeyword::FlexEnd => Ok(Align::End),
        AlignItemsKeyword::Center => Ok(Align::Center),
        _ => Err("a baseline or other alignment"),
    }
}
