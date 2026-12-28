//! What the region judge (`region_judge.rs`, `region_unmatched.rs`) and
//! [`Winners::constant_token`] read of the styles analysis: whether it
//! judges an element, the element's styles, bound properties and winners,
//! a rule, and the token a declaration sets.

use vapors_css::analysis::{Place, Winner};

use super::Winners;
use crate::styles::ElementStyles;

impl Winners<'_> {
    /// Whether the analysis judges the element at `position`: it holds
    /// it, and was given the crate's other sheets.
    pub(in crate::codegen) fn judges(&self, position: (usize, usize)) -> bool {
        self.analysis.others_given && self.at.contains_key(&position)
    }

    /// The element at `position`'s styles, if the analysis holds it.
    pub(in crate::codegen) fn element(&self, position: (usize, usize)) -> Option<&ElementStyles> {
        Some(&self.analysis.elements[*self.at.get(&position)?])
    }

    /// The rule `rule` of the analysis' sheet `sheet`.
    pub(in crate::codegen) fn rule(
        &self,
        (sheet, rule): (usize, usize),
    ) -> Option<&vapors_css::ast::Rule> {
        self.analysis.sheets.get(sheet)?.1.rules.get(rule)
    }

    /// The properties the element at `position` binds with `style:`.
    pub(in crate::codegen) fn bound(
        &self,
        position: (usize, usize),
    ) -> &[vapors_dom::BoundProperty] {
        match self.at.get(&position) {
            Some(&index) => &self.analysis.elements[index].facts.bound,
            None => &[],
        }
    }

    /// The winner of `id` for the element at `position`.
    pub(in crate::codegen) fn winner(
        &self,
        position: (usize, usize),
        id: vapors_css::property::PropertyId,
    ) -> Option<&Winner> {
        let element = &self.analysis.elements[*self.at.get(&position)?];
        element.winners.longhands.get(id.index())
    }

    /// The one token the declaration at `place` sets; `None` for another
    /// value, or a place outside the analysis' sheets (the literal `style`).
    pub(in crate::codegen) fn place_token(
        &self,
        place: &Place,
    ) -> Option<&vapors_css::token::TokenKind> {
        let sheet = &self.analysis.sheets.get(place.sheet)?.1;
        let [vapors_css::ast::ComponentValue::Token(token)] = sheet.rules[place.rule].declarations
            [place.declaration]
            .value
            .as_slice()
        else {
            return None;
        };
        Some(&token.kind)
    }

    /// Every component value the declaration at `place` sets (a
    /// shorthand's are all of its longhands'); `None` for a place
    /// outside the analysis' sheets (the literal `style`).
    pub(in crate::codegen) fn place_values(
        &self,
        place: &Place,
    ) -> Option<&[vapors_css::ast::ComponentValue]> {
        let sheet = &self.analysis.sheets.get(place.sheet)?.1;
        Some(&sheet.rules[place.rule].declarations[place.declaration].value)
    }
}
