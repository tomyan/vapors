//! Each template element's compiled winners
//! (`docs/plans/build-time-styles.md`, row B2): a file-level
//! `static WINNERS_{VAR}: vapors_dom::KeyWinners`, made from the styles
//! analysis (`crate::styles`), which the element's `StyleKey` points at.
//! Only the sheets its references index are listed, renumbered from 0,
//! each with the hash of the text the runtime registers for it.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;

use vapors_css::analysis::{KeyWinners, Match, Place, SheetId, Winner};
use vapors_css::cascade::{INLINE_SHEET, PRESENTATION_SHEET, unshareable};

use super::shell_sheet::in_crate;
use crate::styles::{Analysis, ElementStyles};

/// A component's analysis, with each of its sheets' hash, by element
/// position.
pub(crate) struct Winners<'a> {
    analysis: &'a Analysis,
    /// The component's own scope, which the generated `SCOPE` names.
    own: Option<&'a str>,
    /// The index of the component's own sheet among the analysis'
    /// sheets, when it has a `<style>` (`styles::analyse` puts it after
    /// the user-agent sheet).
    own_index: Option<usize>,
    /// `vapors_css::sheet_hash` of each of `analysis.sheets`' text.
    hashes: &'a [u64],
    at: HashMap<(usize, usize), usize>,
}

impl<'a> Winners<'a> {
    /// # Panics
    /// `hashes` not one a sheet of `analysis`: a defect in the caller.
    pub(crate) fn new(
        analysis: &'a Analysis,
        hashes: &'a [u64],
        (own, styled): (Option<&'a str>, bool),
    ) -> Self {
        assert_eq!(
            hashes.len(),
            analysis.sheets.len(),
            "one hash a sheet of the analysis (styles::OtherSheets::hashes_for)"
        );
        let at = (analysis.elements.iter().enumerate())
            .map(|(index, element)| ((element.line, element.col), index))
            .collect();
        Self {
            analysis,
            own,
            own_index: styled.then_some(1),
            hashes,
            at,
        }
    }

    /// The `KeyWinners` literal of the element at `line`:`col`; `None`
    /// when the analysis holds no element there.
    ///
    /// # Errors
    /// More sheets referenced than a `u8` indexes, naming the count.
    pub(crate) fn literal(&self, line: usize, col: usize) -> Option<Result<String, String>> {
        let element = &self.analysis.elements[*self.at.get(&(line, col))?];
        Some(self.literal_of(element))
    }

    /// True when the stylesheet fixes the flex box's two axes in CSS pixels.
    pub(super) fn fixed_flex(&self, position: (usize, usize)) -> bool {
        use vapors_css::{
            property::longhands::{DISPLAY, HEIGHT, WIDTH},
            token::TokenKind,
        };
        let token = |id| self.constant_token(position, id);
        matches!(token(DISPLAY), Some(TokenKind::Ident(name)) if name.eq_ignore_ascii_case("flex"))
            && [WIDTH, HEIGHT].iter().all(|&id| matches!(token(id), Some(TokenKind::Dimension {value, unit}) if unit == "px" && value.is_finite() && *value > 0.0))
    }

    pub(super) fn baseline_flex(&self, position: (usize, usize)) -> bool {
        use vapors_css::{
            property::longhands::{ALIGN_ITEMS, DISPLAY, HEIGHT},
            token::TokenKind,
        };
        let name = |id, wanted| matches!(self.constant_token(position,id),Some(TokenKind::Ident(n)) if n.eq_ignore_ascii_case(wanted));
        name(DISPLAY, "flex")
            && name(ALIGN_ITEMS, "baseline")
            && matches!(self.constant_token(position,HEIGHT),Some(TokenKind::Dimension {value,unit}) if unit=="px" && value.is_finite() && *value>0.)
    }

    fn constant_token(
        &self,
        position: (usize, usize),
        id: vapors_css::property::PropertyId,
    ) -> Option<&vapors_css::token::TokenKind> {
        let element = &self.analysis.elements[*self.at.get(&position)?];
        let Winner::Constant { place, .. } = &element.winners.longhands[id.index()] else {
            return None;
        };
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

    /// True when the element has at least one conditional rule with
    /// `:hover`, and every such rule is a single compound whose only
    /// pseudo-class is `:hover` and which sets only `background-color`.
    /// Conditional rules without `:hover` do not affect it. A hint only:
    /// the renderer certifies each paint change.
    pub(super) fn hover_fill(&self, position: (usize, usize)) -> bool {
        use vapors_css::selector::PseudoClass;
        let Some(i) = self.at.get(&position) else {
            return false;
        };
        let mut eligible = false;
        for candidate in &self.analysis.elements[*i].winners.rules {
            if !matches!(candidate.verdict, Match::Conditional(_)) {
                continue;
            }
            let rule = &self.analysis.sheets[candidate.sheet].1.rules[candidate.rule];
            let hover = rule
                .selector
                .compounds
                .iter()
                .any(|c| c.pseudo_classes.contains(&PseudoClass::Hover));
            if !hover {
                continue;
            }
            if rule.selector.compounds.len() != 1
                || !rule.conditions.is_empty()
                || rule.selector.compounds[0].pseudo_classes != [PseudoClass::Hover]
                || !rule
                    .declarations
                    .iter()
                    .all(|d| d.name == "background-color")
            {
                return false;
            }
            eligible = true;
        }
        eligible
    }

    /// The analysis' sheets holding a candidate rule of the key that
    /// blocks sharing (`vapors_css::cascade::unshareable`).
    fn blocking(&self, winners: &KeyWinners) -> BTreeSet<usize> {
        let blocks = |rule: &&vapors_css::analysis::ClassifiedRule| {
            let sheet = &self.analysis.sheets[rule.sheet].1;
            unshareable(&sheet.rules[rule.rule]).is_some()
        };
        winners
            .rules
            .iter()
            .filter(blocks)
            .map(|rule| rule.sheet)
            .collect()
    }

    fn literal_of(&self, element: &ElementStyles) -> Result<String, String> {
        let winners = &element.winners;
        let sheets = Sheets::referenced(winners, &self.blocking(winners))?;
        let mut out = String::from("vapors_elements::__wisp::dom::KeyWinners { sheets: &[");
        for &index in &sheets.order {
            let id = sheet_ref(&self.analysis.sheets[index].0, self.own);
            let _ = write!(out, "({id}, {}), ", hash_literal(self.hashes[index]));
        }
        out.push_str("], base: &[");
        for (property, place) in base(winners) {
            let _ = write!(
                out,
                "vapors_elements::__wisp::dom::BaseWinner {{ property: {property}, declaration: {} }}, ",
                sheets.declaration(place)
            );
        }
        out.push_str("], conditional: &[");
        for rule in conditional(winners) {
            let _ = write!(out, "{}, ", sheets.rule(rule.sheet, rule.rule));
        }
        let own = (self
            .own_index
            .and_then(|index| sheets.renumbered.get(&index)))
        .map_or_else(|| "None".to_owned(), |own| format!("Some({own})"));
        let blocked = (self.blocking(winners).iter()).fold(String::new(), |out, sheet| {
            out + &format!("{}, ", sheets.renumbered[sheet])
        });
        let _ = write!(out, "], blocked_by: &[{blocked}], own: {own} }}");
        Ok(out)
    }
}

/// The sheets a key's references index, in the analysis' order: the
/// user-agent sheet first, always.
struct Sheets {
    order: Vec<usize>,
    renumbered: HashMap<usize, u8>,
}

impl Sheets {
    fn referenced(winners: &KeyWinners, blocking: &BTreeSet<usize>) -> Result<Self, String> {
        let mut used = BTreeSet::from([0]);
        used.extend(blocking);
        used.extend(conditional(winners).map(|rule| rule.sheet));
        used.extend(base(winners).filter_map(|(_, place)| in_rule(place)));
        let order: Vec<usize> = used.into_iter().collect();
        let renumbered = (order.iter().enumerate())
            .map(|(new, &old)| u8::try_from(new).map(|new| (old, new)))
            .collect::<Result<_, _>>()
            .map_err(|_| {
                format!(
                    "the element's winners reference {} sheets; a KeyWinners indexes at most 256",
                    order.len()
                )
            })?;
        Ok(Self { order, renumbered })
    }

    fn rule(&self, sheet: usize, rule: usize) -> String {
        format!(
            "vapors_elements::__wisp::dom::RuleRef {{ sheet: {}, rule: {rule} }}",
            self.renumbered[&sheet]
        )
    }

    fn declaration(&self, place: Place) -> String {
        match place.sheet {
            INLINE_SHEET => format!(
                "vapors_elements::__wisp::dom::DeclarationRef::Inline({})",
                place.declaration
            ),
            PRESENTATION_SHEET => format!(
                "vapors_elements::__wisp::dom::DeclarationRef::Presentation({})",
                place.declaration
            ),
            sheet => format!(
                "vapors_elements::__wisp::dom::DeclarationRef::Rule {{ rule: {}, declaration: {} }}",
                self.rule(sheet, place.rule),
                place.declaration
            ),
        }
    }
}

/// `place`'s sheet when it is in a rule, not the literal `style` or a
/// presentation attribute.
fn in_rule(place: Place) -> Option<usize> {
    (place.sheet != INLINE_SHEET && place.sheet != PRESENTATION_SHEET).then_some(place.sheet)
}

/// Each property's always declaration: a constant winner's, or a
/// variable winner's base; longhands by index, then custom properties.
fn base(winners: &KeyWinners) -> impl Iterator<Item = (String, Place)> + '_ {
    let longhands = (winners.longhands.iter().enumerate()).filter_map(|(index, winner)| {
        Some((
            format!("vapors_elements::__wisp::dom::PropertyRef::Longhand({index})"),
            always(winner)?,
        ))
    });
    let custom = (winners.custom.iter()).filter_map(|(name, winner)| {
        Some((
            format!("vapors_elements::__wisp::dom::PropertyRef::Custom({name:?})"),
            always(winner)?,
        ))
    });
    longhands.chain(custom)
}

fn always(winner: &Winner) -> Option<Place> {
    match winner {
        Winner::Constant { place, .. } => Some(*place),
        Winner::Variable { base, .. } => *base,
        Winner::Undeclared { .. } => None,
    }
}

/// The candidate rules decided at run time.
fn conditional(
    winners: &KeyWinners,
) -> impl Iterator<Item = &vapors_css::analysis::ClassifiedRule> {
    (winners.rules.iter()).filter(|rule| matches!(rule.verdict, Match::Conditional(_)))
}

/// `id` as the runtime names it: the component's own scope as its
/// `SCOPE` constant, any other sheet by `shell::in_crate`, which makes
/// `SCOPE` too.
fn sheet_ref(id: &SheetId, own: Option<&str>) -> String {
    match id {
        SheetId::UserAgent => "vapors_elements::__wisp::dom::SheetRef::UserAgent".to_owned(),
        SheetId::Scope(scope) if Some(scope.as_str()) == own => {
            "vapors_elements::__wisp::dom::SheetRef::Scope(SCOPE)".to_owned()
        }
        SheetId::Scope(scope) => format!(
            "vapors_elements::__wisp::dom::SheetRef::Scope({})",
            in_crate(scope)
        ),
        SheetId::Global(file) => format!(
            "vapors_elements::__wisp::dom::SheetRef::Global({})",
            in_crate(file)
        ),
    }
}

/// `hash` as a hex literal in groups of four digits, as clippy's
/// `unreadable_literal` asks of the generated code.
pub(super) fn hash_literal(hash: u64) -> String {
    let hex = format!("{hash:016x}");
    let groups: Vec<&str> = (0..4).map(|group| &hex[group * 4..group * 4 + 4]).collect();
    format!("0x{}", groups.join("_"))
}
