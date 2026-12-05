//! The cascade: stylesheets by origin in, computed styles per element out.
//!
//! Cascade order (Cascade Level 4 section 6): origin and importance
//! (user agent normal, author normal, author important, user agent
//! important), then specificity, then source order. Unmatched properties
//! inherit when the table says so, else take their initial value.

mod buckets;
mod collect;
mod compiled;
mod compute;
mod compute_resolve;
mod compute_source;
mod computed;
mod conditions;
mod declared;
mod environment;
mod font_weight;
mod inline;
mod media;
mod media_eval;
mod media_feature;
mod media_input;
mod media_items;
mod media_range;
pub mod overflow;
mod presentation;
mod restyle;
mod share;
mod supports;

pub use compiled::CompiledRules;
pub use presentation::{PRESENTATION_ATTRIBUTES, PRESENTATION_SHEET, SVG_TAGS, declarations_of};
pub use share::{Unshareable, rule_indices_for_key, unshareable};
pub(crate) use {collect::rank, compute::initial, compute::resolve_for};
pub use {
    computed::ComputedStyle,
    environment::{Environment, Pointer},
};
pub(crate) use {font_weight::is_parent_relative, inline::INLINE_SPECIFICITY};
pub use {inline::INLINE_SHEET, restyle::RestyleScope};

pub use crate::viewport_reads::tracking_viewport_reads;

use crate::Result;
use crate::ast::{Keyframes, Rule, Stylesheet};
use crate::selector::Element;
use conditions::Conditions;

/// Where a stylesheet comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The element layer's defaults.
    UserAgent,
    /// The component's `<style>` and any sheet the app adds.
    Author,
}

/// Check one at-rule condition at parse time.
pub(crate) fn validate_condition(condition: &crate::ast::Condition) -> Result<()> {
    Conditions::parse(std::slice::from_ref(condition)).map(|_| ())
}

/// One rule with its conditions parsed, in cascade order.
pub(crate) struct CascadeRule {
    pub(crate) origin: Origin,
    pub(crate) rule: Rule,
    pub(crate) conditions: Conditions,
    /// Position in the combined source order.
    pub(crate) order: usize,
    /// Which sheet it came from: 0 for the first added to the cascade.
    pub(crate) sheet: usize,
}

/// Stylesheets by origin, ready to compute styles.
pub struct Cascade {
    rules: Vec<CascadeRule>,
    /// Where each sheet's rules start in `rules`, by the order sheets
    /// were added: a rule found by its sheet and place at once.
    sheet_starts: Vec<usize>,
    keyframes: Vec<Keyframes>,
    buckets: buckets::Buckets,
    /// Every attribute name a selector reads (`selector::attribute_names`).
    selected: std::collections::BTreeSet<String>,
    /// Every state flag a selector tests (`selector::state_flags`).
    selected_states: crate::tree::States,
}

impl Default for Cascade {
    fn default() -> Self {
        Self::new()
    }
}

impl Cascade {
    /// An empty cascade.
    #[must_use]
    pub fn new() -> Self {
        Self {
            rules: Vec::new(),
            sheet_starts: Vec::new(),
            keyframes: Vec::new(),
            buckets: buckets::Buckets::default(),
            selected: std::collections::BTreeSet::new(),
            selected_states: crate::tree::States::NONE,
        }
    }

    /// Add a user-agent stylesheet.
    #[must_use]
    pub fn user_agent(self, sheet: Stylesheet) -> Self {
        self.add(Origin::UserAgent, sheet)
    }

    /// Add an author stylesheet.
    #[must_use]
    pub fn author(self, sheet: Stylesheet) -> Self {
        self.add(Origin::Author, sheet)
    }

    fn add(mut self, origin: Origin, sheet: Stylesheet) -> Self {
        let index = self.sheet_starts.len();
        self.sheet_starts.push(self.rules.len());
        for rule in sheet.rules {
            let conditions =
                Conditions::parse(&rule.conditions).expect("the parser accepted these conditions");
            self.buckets.insert(&rule.selector, self.rules.len());
            self.note_selected(&rule.selector);
            self.rules.push(CascadeRule {
                origin,
                order: self.rules.len(),
                sheet: index,
                rule,
                conditions,
            });
        }
        self.keyframes.extend(sheet.keyframes);
        self
    }

    /// The `@keyframes` block named `name`; the last one declared wins.
    #[must_use]
    pub fn keyframes(&self, name: &str) -> Option<&Keyframes> {
        self.keyframes.iter().rev().find(|k| k.name == name)
    }

    /// The rules whose subject compound could match `element`: those
    /// bucketed under its id, one of its classes, its tag, or none of
    /// these, in source order. The matcher runs on these only.
    pub fn candidates<E: Element>(&self, element: &E) -> impl Iterator<Item = &Rule> {
        self.candidate_rules(element).map(|r| &r.rule)
    }

    /// Every rule of every sheet, in cascade order.
    pub fn rules(&self) -> impl Iterator<Item = &Rule> {
        self.rules.iter().map(|r| &r.rule)
    }

    /// Rule `rule` of the sheet added `sheet`-th (the first `user_agent`
    /// or `author` call is 0), as `Stylesheet::rules` held it: `add`
    /// keeps every rule of a sheet, in order.
    #[must_use]
    pub fn sheet_rule(&self, sheet: usize, rule: usize) -> Option<&Rule> {
        self.rule_index(sheet, rule)
            .map(|index| &self.rules[index].rule)
    }

    /// The index among this cascade's rules of rule `rule` of the sheet
    /// added `sheet`-th; `None` when there is no such rule.
    #[must_use]
    pub fn rule_index(&self, sheet: usize, rule: usize) -> Option<usize> {
        let start = *self.sheet_starts.get(sheet)?;
        let end = self
            .sheet_starts
            .get(sheet + 1)
            .copied()
            .unwrap_or(self.rules.len());
        let index = start + rule;
        (index < end).then_some(index)
    }

    /// The rule at `index` among this cascade's rules, with whether it
    /// sits under `@media`, `@supports` or `@container` conditions.
    #[must_use]
    pub fn rule_at(&self, index: usize) -> Option<(&Rule, bool)> {
        let rule = self.rules.get(index)?;
        Some((&rule.rule, !rule.rule.conditions.is_empty()))
    }

    pub(crate) fn candidate_rules<E: Element>(
        &self,
        element: &E,
    ) -> impl Iterator<Item = &CascadeRule> {
        self.buckets
            .candidates(element)
            .into_iter()
            .map(|i| &self.rules[i])
    }

    /// The computed style of one element given its parent's.
    ///
    /// # Errors
    /// A `var()` that does not resolve, or a substituted value that fails
    /// the property's grammar, naming the declaration's position.
    pub fn compute<E: Element>(
        &self,
        element: &E,
        parent: Option<&ComputedStyle>,
        env: &Environment,
    ) -> Result<ComputedStyle> {
        let inline = inline::declarations(element)?;
        let presentation = presentation::declarations(element)?;
        let attached = collect::Attached {
            presentation: &presentation,
            inline: &inline,
        };
        let winners = collect::winners(self.candidate_rules(element), element, env, attached);
        compute::style(&winners, parent, env)
    }

    /// The computed style of `root` and every descendant, in document
    /// order.
    ///
    /// # Errors
    /// As [`Cascade::compute`], for the first element that fails.
    pub fn compute_tree<E: Element>(
        &self,
        root: &E,
        env: &Environment,
    ) -> Result<Vec<(E, ComputedStyle)>> {
        let mut out = Vec::new();
        self.compute_subtree(root, None, env, &mut out)?;
        Ok(out)
    }

    fn compute_subtree<E: Element>(
        &self,
        element: &E,
        parent: Option<&ComputedStyle>,
        env: &Environment,
        out: &mut Vec<(E, ComputedStyle)>,
    ) -> Result<()> {
        let style = self.compute(element, parent, env)?;
        let index = out.len();
        out.push((element.clone(), style));
        for child in element.children() {
            let parent_style = out[index].1.clone();
            self.compute_subtree(&child, Some(&parent_style), env, out)?;
        }
        Ok(())
    }

    /// Which elements a flip of `flag` on one element can restyle. See
    /// `docs/css.md`, "Incremental restyle".
    #[must_use]
    pub fn restyle_scope(&self, flag: crate::tree::States) -> RestyleScope {
        restyle::scope(self.rules.iter().map(|r| &r.rule), flag)
    }

    /// [`Cascade::restyle_scope`] from the selectors alone: a flag on a
    /// subject compound scopes the element only, even when its rule sets
    /// an inherited property. For a caller that compares each restyled
    /// element's computed style with its last and restyles the children
    /// when it changed, which covers what they inherit.
    #[must_use]
    pub fn restyle_scope_of_selectors(&self, flag: crate::tree::States) -> RestyleScope {
        restyle::selectors_scope(self.rules.iter().map(|r| &r.rule), flag)
    }
}
