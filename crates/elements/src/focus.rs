//! Focus (3-E2a): one focused element per document. Focusable are
//! `button`, `input`, `textarea`, `select`, `summary`, `a` with `href`
//! and any element with `tabindex` 0 or -1, unless disabled or without a
//! box; Tab and Shift+Tab move through those whose tabindex is not -1,
//! in tree order, and past the last focus leaves the page (nothing has
//! focus), as in Chromium. A move fires `blur` and `focusout` on the
//! element losing focus, then `focus` and `focusin` on the one gaining
//! it, as Chromium orders them (`focus_move.rs`); `:focus` is set on
//! the element and `:focus-within` on it and its ancestors.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_css::tree::States;
use vapors_dom::NodeId;

use crate::document::Document;
use crate::focus_style::Focus;

/// Focusable without a `tabindex`.
const INTERACTIVE: [&str; 5] = ["button", "input", "textarea", "select", "summary"];

impl Document {
    /// The focused element, or `None` when the body has focus.
    #[must_use]
    pub fn active_element(&self) -> Option<NodeId> {
        self.focused.filter(|node| self.contains(*node))
    }

    /// Whether the focused element matches `:focus-visible`: focus that
    /// arrived after a key (by Tab, or by script after a key), or on a
    /// text field, as Chromium's heuristic has it; not after a press.
    #[must_use]
    pub fn focus_visible(&self) -> bool {
        self.active_element().is_some_and(|node| {
            self.arena
                .get(node, "focus_visible")
                .element()
                .is_some_and(|element| element.states.contains(States::FOCUS_VISIBLE))
        })
    }

    fn is_text_field(&self, node: NodeId) -> bool {
        match self.tag(node) {
            Some("textarea") => true,
            Some("input") => {
                // HTML attribute values compare case-insensitively
                let kind = self.attribute(node, "type").map(str::to_ascii_lowercase);
                matches!(
                    kind.as_deref(),
                    None | Some(
                        "text" | "search" | "email" | "url" | "password" | "tel" | "number"
                    )
                )
            }
            _ => false,
        }
    }

    /// Moves focus to `node` (`None`: to nothing), firing the focus
    /// events; nothing happens when it already has focus, or when it
    /// cannot take focus now ([`Focus`] says which), as in Chromium.
    pub fn focus(document: &Rc<RefCell<Document>>, node: Option<NodeId>) -> Focus {
        document.borrow_mut().settle.pending = None;
        if let Some(node) = node {
            let now = document.borrow().focusability(node);
            if now == Focus::Pending {
                document.borrow_mut().settle.pending = Some(node);
            }
            if now != Focus::Done {
                return now;
            }
        }
        let had = document.borrow().active_element();
        if had != node {
            crate::focus_move::move_focus(document, had, node);
        }
        Focus::Done
    }

    /// `node` takes focus: the flags move, and a number field notes
    /// what it will commit against and selects its text on keyboard
    /// focus.
    pub(crate) fn take_focus(&mut self, node: Option<NodeId>) {
        self.focused = node;
        self.set_flag_on(States::FOCUS, node);
        let visible = node.filter(|node| self.keyboard || self.is_text_field(*node));
        self.set_flag_on(States::FOCUS_VISIBLE, visible);
        self.set_flag_chain(States::FOCUS_WITHIN, node);
        if let Some(node) = node {
            let keyboard = self.keyboard;
            self.number_focused(node, keyboard);
            self.text_focused(node, keyboard);
        }
    }

    /// The element Tab (or, `back`, Shift+Tab) moves focus to: the next
    /// in tree order that Tab visits; past the last, `None` (focus leaves
    /// the page, as in Chromium: only a focus trap wraps), and from
    /// `None` the first. Decided by [`Document::focusability`], the rule
    /// `focus` uses, so the two agree and the answer is always
    /// [`Focus::Done`] (review-fable-input M2).
    pub(crate) fn next_in_tab_order(&self, back: bool) -> Option<NodeId> {
        // every element in tree order, so a focused element outside the
        // Tab order (tabindex -1) still has a place to go on from
        let mut all = self.elements();
        if back {
            all.reverse();
        }
        let from = self
            .active_element()
            .and_then(|node| all.iter().position(|n| *n == node))
            .map_or(0, |at| at + 1);
        all[from.min(all.len())..]
            .iter()
            .copied()
            .find(|node| self.tabbable(*node))
    }

    /// When `removed` is, or holds, the focused element: nothing has
    /// focus, and `:focus` and `:focus-within` clear (review-v81). No
    /// `blur` fires, as Chromium sends none for a removed element.
    pub(crate) fn drop_focus_within(&mut self, removed: NodeId) {
        let Some(focused) = self.active_element() else {
            return;
        };
        if self.chain(focused).contains(&removed) {
            self.focused = None;
            self.set_flag_on(States::FOCUS, None);
            self.set_flag_chain(States::FOCUS_WITHIN, None);
        }
    }

    /// The nearest element holding `node` (or `node`) that a press
    /// focuses: any focusable one, `tabindex=-1` included.
    pub(crate) fn focusable_holding(&self, node: NodeId) -> Option<NodeId> {
        self.chain(node).into_iter().find(|n| self.focusable(*n))
    }

    fn tabbable(&self, node: NodeId) -> bool {
        self.focusability(node) == Focus::Done && self.attribute(node, "tabindex") != Some("-1")
    }

    /// Whether `node` was focusable at the last update: a press's
    /// target and an accessibility action read the painted frame, where
    /// Tab and `focus` compute styles now (`focusability`).
    pub(crate) fn focusable(&self, node: NodeId) -> bool {
        let drawn = self
            .painted
            .as_ref()
            .is_some_and(|painted| painted.is_visible(node));
        drawn && self.focus_candidate(node)
    }

    /// Whether `node`'s tag and attributes let it take focus: a control,
    /// `a` with `href` or an element with `tabindex`, and not disabled.
    pub(crate) fn focus_candidate(&self, node: NodeId) -> bool {
        self.tag(node)
            .is_some_and(|tag| focus_candidate_of(tag, |name| self.attribute(node, name)))
    }

    /// Whether `node` is a form control with a `disabled` attribute.
    pub(crate) fn is_disabled_control(&self, node: NodeId) -> bool {
        self.tag(node).is_some_and(|tag| INTERACTIVE.contains(&tag))
            && self.attribute(node, "disabled").is_some()
    }
}

/// Whether an element of `tag` is a form control.
pub(crate) fn is_control(tag: &str) -> bool {
    INTERACTIVE.contains(&tag)
}

/// Whether an element of `tag`, with the attributes `attribute` reads,
/// can take focus: a control, `a` with `href` or an element with
/// `tabindex`, and not a disabled control. A node's and a template
/// element's (`instance_restyle.rs`) answer.
pub(crate) fn focus_candidate_of<'a>(
    tag: &str,
    attribute: impl Fn(&str) -> Option<&'a str>,
) -> bool {
    let control = INTERACTIVE.contains(&tag);
    let named = control || (tag == "a" && attribute("href").is_some());
    let indexed = matches!(attribute("tabindex"), Some("0" | "-1"));
    (named || indexed) && !(control && attribute("disabled").is_some())
}

/// A `tabindex` the tree refuses: a positive one (it orders focus by
/// number, which the WAI-ARIA Authoring Practices advise against) or one
/// that is not a whole number.
pub(crate) fn tabindex_refusal(value: Option<&str>) -> Option<String> {
    let value = value?;
    match value.trim().parse::<i32>() {
        Ok(0 | -1) => None,
        Ok(_) | Err(_) => Some(format!(
            "tabindex=\"{value}\": a tabindex is 0 (in the Tab order) or -1 (focusable by a press or by script only); a positive one, which orders focus by number, is refused"
        )),
    }
}
