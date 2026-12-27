//! Debug check of the styles an update kept: every element's style
//! computed afresh from the root equals the kept one. It runs after an
//! update that marked an inserted or removed child's siblings by what
//! the sheets reach (splice.md (b2)), and after one that kept the
//! styles across a viewport size change
//! (docs/plans/resize-keeps-styles.md). A difference names the
//! element, the property, and for each of the two what to fix.
//!
//! The comparison covers every element, so it also meets a style an
//! earlier update left stale for another reason; its message gives the
//! two reasons it ran as candidates, not as the cause.
//!
//! Debug builds only, and O(elements) per such update. After an insert
//! or remove it would be sampled or dropped once the narrowing has run
//! in the corpus tests for a while with no mismatch. After a size
//! change it stays until the relaxed guard `vapors_css`'s
//! `viewport_reads.rs` declares is retired: it is the only check of a
//! computed style that read the viewport size without
//! `viewport_reads::note`, and release builds keep such a style across
//! a resize with no failure. It compares computed styles only: a used
//! style that came to read the viewport size (`restyle_used.rs` reads
//! the scale alone today) would pass it.

use vapors_css::cascade::ComputedStyle;
use vapors_dom::NodeId;

use crate::check::elements;
use crate::document::Document;
use crate::style::Styles;
use crate::update::{Viewport, environment};

/// What differs between the kept style of an element and its fresh
/// one, for the message: a missing kept style, the first longhand whose
/// values differ (found over every longhand, so one the fresh style
/// leaves unset while the kept style set it is named), or else the part
/// of the style outside the longhands.
pub(crate) fn differing_property(kept: Option<&ComputedStyle>, fresh: &ComputedStyle) -> String {
    let Some(kept) = kept else {
        return "no kept style".to_owned();
    };
    fresh
        .iter()
        .find(|(id, value)| kept.get(*id) != *value)
        .map_or_else(
            || {
                "the longhands are equal; the custom properties, font size, colour or the winning declarations differ"
                    .to_owned()
            },
            |(id, value)| {
                format!(
                    "`{}` is {} fresh, {} kept",
                    id.name(),
                    value.to_css(),
                    kept.get(id).to_css()
                )
            },
        )
}

/// Why an update's kept styles are checked against fresh ones.
#[derive(Clone, Copy)]
pub(crate) struct Checked {
    /// A child was inserted or removed and its siblings marked by what
    /// the sheets reach.
    pub(crate) narrowed: bool,
    /// The viewport the styles were kept from, when its size changed.
    pub(crate) resized_from: Option<Viewport>,
}

impl Checked {
    pub(crate) fn any(self) -> bool {
        self.narrowed || self.resized_from.is_some()
    }
}

impl Document {
    /// Panics on the first element whose kept style differs from a
    /// fresh one, saying what to look at for each reason in `why`.
    pub(crate) fn check_kept_styles(&self, viewport: Viewport, why: Checked) {
        let kept = self.kept.as_ref().expect("restyle sets it");
        let env = environment(viewport);
        let mut fresh = Styles::default();
        for node in elements(&self.arena, self.root()) {
            let parent = self.parent(node).map(|p| fresh.of(p));
            let style = self
                .sheets
                .compute_element(&self.arena, node, parent, &env)
                .unwrap_or_else(|error| panic!("the fresh restyle of {node:?} failed: {error}"));
            assert!(
                kept.styles.get(node) == Some(&style),
                "{}",
                self.kept_style_mismatch(node, kept.styles.get(node), &style, (viewport, why))
            );
            let style = fresh.alloc(style);
            fresh.set(node, style);
        }
    }

    /// The panic's message: how `node`'s `kept` style differs from the
    /// `fresh` one at `viewport`, then each reason in `why` as a
    /// candidate with its fix and reproduction.
    fn kept_style_mismatch(
        &self,
        node: NodeId,
        kept: Option<&ComputedStyle>,
        fresh: &ComputedStyle,
        (viewport, why): (Viewport, Checked),
    ) -> String {
        let mut message = format!(
            "a kept style of {} differs from a fresh one at {}: {}.",
            self.describe(node),
            size(viewport),
            differing_property(kept, fresh)
        );
        if let Some(from) = why.resized_from {
            message += &resized_fix(from, viewport);
        }
        if why.narrowed {
            message += &self.narrowed_fix(node);
        }
        message + OTHERWISE
    }

    /// What to fix if a narrowed restyle missed `node`.
    fn narrowed_fix(&self, node: NodeId) -> String {
        let selectors = self.sheets.sibling_selectors(&self.arena, node);
        let (matching, other): (Vec<_>, Vec<_>) = selectors.into_iter().partition(|s| s.1);
        let named = |list: Vec<(String, bool)>| list.into_iter().map(|s| s.0).collect::<Vec<_>>();
        format!(
            " A child was inserted, removed or moved (`mark_moved_within`) in this update and its siblings marked by what the sheets reach. If that restyle missed this element: the sheets' sibling-reaching selectors matching it now are {:?}, the others {:?}. Fix: `SiblingDeps::of_selector` (style/sibling_deps.rs) must reach it and `SiblingKeys` (style/sibling_keys.rs) must not filter it out; reproduce with the test that inserted, removed or moved the child.",
            named(matching),
            named(other)
        )
    }

    /// `tag#id.class.class` for a message.
    pub(crate) fn describe(&self, node: NodeId) -> String {
        let Some(element) = self.arena.get(node, "restyle").element() else {
            return format!("{node:?}");
        };
        let id = element
            .attributes
            .get("id")
            .map(|id| format!("#{id}"))
            .unwrap_or_default();
        let classes: String = element
            .attributes
            .get("class")
            .map(|classes| {
                classes
                    .split_ascii_whitespace()
                    .fold(String::new(), |out, c| out + "." + c)
            })
            .unwrap_or_default();
        format!("<{}{id}{classes}> ({node:?})", element.tag)
    }
}

/// What every message ends with: neither candidate is established.
const OTHERWISE: &str = " The comparison covers every element and runs only after an insert or removal narrowed a restyle or a size change kept the styles, so it cannot tell the cause: if it is not one named above, something else left this style stale, in this update or an earlier one.";

/// What to fix if a style kept across a size change `from` one
/// viewport `to` another read the size.
fn resized_fix(from: Viewport, to: Viewport) -> String {
    format!(
        " The viewport's size changed from {} to {} and the styles were kept. If this style depends on the size, its reader did not record the read. Fix: the reader must call `viewport_reads::note` (crates/css/src/viewport_reads.rs), as `Length::to_px` and `Feature::holds` do. Reproduce: in a debug build, update the page at {}, then at {}.",
        size(from),
        size(to),
        size(from),
        size(to)
    )
}

/// `800x600 at scale 1`.
fn size(viewport: Viewport) -> String {
    format!(
        "{}x{} at scale {}",
        viewport.width, viewport.height, viewport.scale
    )
}

#[cfg(test)]
#[path = "restyle_check_tests.rs"]
mod tests;
