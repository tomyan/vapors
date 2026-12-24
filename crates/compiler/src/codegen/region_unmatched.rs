//! A guard longhand's winner as one element sees it (E559 P2, E600-S3go):
//! a winner decided at run time among conditional rules is its base when
//! the element's static facts show no overrider can match it. Two facts
//! are read, from the overrider's subject compound: an attribute selector
//! names an attribute the element neither has literally nor binds; and
//! `:focus` or `:focus-visible` on an element without a `tabindex`,
//! literal or bound (no member tag takes focus by itself: `PLAIN_TAGS`).

use vapors_css::analysis::{Constancy, Place, Winner};
use vapors_css::property::PropertyId;
use vapors_css::selector::PseudoClass;
use vapors_css::token::TokenKind;

use super::key_winners::Winners;
use crate::styles::ElementStyles;

/// A guard longhand's winner for one element.
pub(super) enum Effective<'a> {
    /// One declaration's single token, or `None` for another value.
    Token(Option<&'a TokenKind>),
    /// No declaration: the initial value.
    Undeclared,
    /// Decided at run time by an overrider that can match.
    Variable,
    /// Anything else the guard cannot judge (a value from the parent).
    Unknown,
}

impl Winners<'_> {
    /// `id`'s winner for the element at `position`.
    pub(super) fn effective(&self, position: (usize, usize), id: PropertyId) -> Effective<'_> {
        match self.winner(position, id) {
            Some(Winner::Constant {
                place,
                value: Constancy::Constant,
            }) => Effective::Token(self.place_token(place)),
            Some(Winner::Undeclared {
                value: Constancy::Constant,
            }) => Effective::Undeclared,
            Some(Winner::Variable { base, overriders })
                if self.none_can_match(position, overriders) =>
            {
                base.as_ref()
                    .map_or(Effective::Undeclared, |place: &Place| {
                        Effective::Token(self.place_token(place))
                    })
            }
            Some(Winner::Variable { .. }) => Effective::Variable,
            _ => Effective::Unknown,
        }
    }

    /// Whether static facts show no rule of `overriders` matches the element at `position`.
    fn none_can_match(&self, position: (usize, usize), overriders: &[(usize, usize)]) -> bool {
        let Some(element) = self.element(position) else {
            return false;
        };
        overriders.iter().all(|&at| {
            self.rule(at)
                .is_some_and(|rule| cannot_match(rule, element))
        })
    }
}

/// Whether `rule`'s subject compound cannot match `element` by its static facts.
fn cannot_match(rule: &vapors_css::ast::Rule, element: &ElementStyles) -> bool {
    let Some(subject) = rule.selector.compounds.last() else {
        return false;
    };
    let absent = subject
        .attributes
        .iter()
        .any(|attribute| !may_have(element, &attribute.name));
    let focus = [PseudoClass::Focus, PseudoClass::FocusVisible];
    let unfocusable =
        subject.pseudo_classes.iter().any(|p| focus.contains(p)) && !may_have(element, "tabindex");
    absent || unfocusable
}

/// Whether `element` may carry attribute `name`: literally, by an
/// expression, or as the class, style or scope attribute its key fixes.
fn may_have(element: &ElementStyles, name: &str) -> bool {
    let facts = &element.facts;
    let fixed = match name.to_ascii_lowercase().as_str() {
        "class" => !facts.classes.is_empty() || !facts.toggles.is_empty(),
        "style" => facts.style.is_some() || !facts.bound.is_empty(),
        // a scoped sheet's rules carry the scope attribute the key sets
        scope if scope == vapors_dom::SCOPE_ATTRIBUTE => facts.scope.is_some(),
        _ => false,
    };
    fixed
        || facts
            .literal_attributes
            .iter()
            .any(|(n, _)| n.eq_ignore_ascii_case(name))
        || facts
            .expression_attributes
            .iter()
            .any(|n| n.eq_ignore_ascii_case(name))
}
