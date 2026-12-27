//! The rules a node-free instance's template element cannot answer: one
//! that tests a state the element could take and matches it with its
//! state tests removed, and one whose `:has()` could find the element.
//! A template element takes no state, so the first would style it
//! differently as a node in that state, and no ancestor's match sees
//! template elements for the second. Removing a test only widens a
//! match, so the refusal never misses an element a rule reaches; it also
//! refuses a rule on the root's state that reaches a member
//! (`.row:hover .cell`), which the root, a node, could answer: a known
//! over-refusal. A refused instance mounts node by node, where every
//! rule is answered.

use vapors_css::ast::{Rule, Stylesheet};
use vapors_css::selector::{
    AttributeOperator, AttributeSelector, Compound, Element, PseudoClass, Selector, matches,
    state_flags,
};
use vapors_css::tree::States;
use vapors_dom::StyleKey;

/// The states any template element could take: from the pointer.
const POINTER: States = States::HOVER.union(States::ACTIVE);

/// Every state a node takes: tested where a template element below the
/// root is a control or can take focus (`focus.rs`
/// `focus_candidate_of`), which the instance judge admits none to (it
/// refuses interactive tags and every attribute but `class` and
/// `style`); a hand-built template may hold one.
const EVERY: States = POINTER
    .union(States::FOCUS)
    .union(States::FOCUS_VISIBLE)
    .union(States::FOCUS_WITHIN)
    .union(States::CHECKED)
    .union(States::DISABLED)
    .union(States::ENABLED)
    .union(States::INVALID);

/// Every rule added so far that tests a state or holds `:has()`.
#[derive(Clone, Debug, Default)]
pub(crate) struct InstanceRisks {
    risks: Vec<Risk>,
}

#[derive(Clone, Debug)]
struct Risk {
    /// The rule's selector as written, for the refusal.
    named: String,
    /// Every state it tests.
    tested: States,
    /// Its selector without its pointer tests, then without every state
    /// test.
    widened: [Selector; 2],
    /// The selectors of every `:has()` in it, widened alike.
    relatives: Vec<[Selector; 2]>,
}

impl InstanceRisks {
    /// These risks and `sheet`'s.
    pub(crate) fn with(mut self, sheet: &Stylesheet) -> Self {
        self.risks.extend(sheet.rules.iter().filter_map(Risk::of));
        self
    }

    /// Why `element`, a template element of `key`, cannot be answered
    /// without a node, naming every rule that reaches it, if one does;
    /// `interactive`, whether a template element of its instance below
    /// the root is a control or can take focus.
    pub(crate) fn refusal(
        &self,
        element: &impl Element,
        key: &StyleKey,
        interactive: bool,
    ) -> Option<String> {
        let (taken, form) = if interactive {
            (EVERY, 1)
        } else {
            (POINTER, 0)
        };
        let reaches = |risk: &&Risk| risk.reaches(element, key, taken, form);
        self.risks.iter().find(reaches)?;
        let named: Vec<String> = (self.risks.iter().filter(reaches))
            .map(|risk| format!("`{}`", risk.named))
            .collect();
        Some(format!(
            "a node-free instance's element is reached by the rules {}: each tests a state the element would take as a node, or finds it by :has(), which a template element cannot answer; mount the instance node by node",
            named.join(", ")
        ))
    }
}

impl Risk {
    /// `rule` as a risk, when it tests a state or holds `:has()`.
    fn of(rule: &Rule) -> Option<Self> {
        let tested = state_flags(&rule.selector);
        let relatives = relatives_of(&rule.selector);
        let risky = shares(tested, EVERY) || !relatives.is_empty();
        risky.then(|| Self {
            named: vapors_css::serialize::component_values(&rule.prelude)
                .trim()
                .to_owned(),
            tested,
            widened: widen_both(&rule.selector),
            relatives: relatives.iter().map(widen_both).collect(),
        })
    }

    /// Whether this rule reaches `element`, a template element of `key`
    /// that could take the states `taken` (`form` indexing the widened
    /// selectors that drop them).
    fn reaches(&self, element: &impl Element, key: &StyleKey, taken: States, form: usize) -> bool {
        let found = |selector: &Selector| may_match(selector, key) && matches(selector, element);
        let by_state = shares(self.tested, taken) && found(&self.widened[form]);
        by_state || self.relatives.iter().any(|relative| found(&relative[form]))
    }
}

/// Whether `selector`'s subject could be an element of `key`, by what a
/// key fixes: its tag, its id, its classes (toggled ones included) and
/// its scope. A cheap test before the full match; never false for an
/// element the match would take.
fn may_match(selector: &Selector, key: &StyleKey) -> bool {
    let subject = (selector.compounds.last()).expect("a selector has a compound");
    let tag =
        (subject.tag.as_deref()).is_none_or(|tag| tag == "*" || tag.eq_ignore_ascii_case(key.tag));
    let id = (subject.id.as_deref()).is_none_or(|id| attribute_of(key, "id") == Some(id));
    let class = |class: &String| {
        let class = class.as_str();
        key.classes.contains(&class) || key.toggles.contains(&class)
    };
    let scoped = subject
        .attributes
        .iter()
        .all(|attribute| in_scope(attribute, key));
    tag && id && subject.classes.iter().all(class) && scoped
}

/// Whether `attribute` could hold on an element of `key`: false only for
/// a test of the scope attribute's value that the key's scope fails.
fn in_scope(attribute: &AttributeSelector, key: &StyleKey) -> bool {
    let scope_value = attribute.name == vapors_dom::SCOPE_ATTRIBUTE
        && attribute.operator == AttributeOperator::Equals;
    let same = |scope: &str| {
        if attribute.case_insensitive {
            scope.eq_ignore_ascii_case(&attribute.value)
        } else {
            scope == attribute.value
        }
    };
    !scope_value || key.scope.is_some_and(same)
}

/// The value `key` fixes for the attribute `name`.
fn attribute_of<'a>(key: &'a StyleKey, name: &str) -> Option<&'a str> {
    (key.attributes.iter()).find_map(|(n, value)| (*n == name).then_some(*value))
}

/// `selector` without its pointer tests, then without every state test.
fn widen_both(selector: &Selector) -> [Selector; 2] {
    [widen(selector, POINTER), widen(selector, EVERY)]
}

/// `selector` with every pseudo-class that tests one of `states`, or
/// holds a selector that does, removed: what it matches whatever state
/// the elements are in, and more.
fn widen(selector: &Selector, states: States) -> Selector {
    let mut widened = selector.clone();
    for compound in &mut widened.compounds {
        (compound.pseudo_classes).retain(|pseudo| !pseudo_tests(pseudo, states));
    }
    widened
}

/// Whether `pseudo` tests one of `states`, itself or in a selector it holds.
fn pseudo_tests(pseudo: &PseudoClass, states: States) -> bool {
    let alone = Selector {
        compounds: vec![Compound {
            pseudo_classes: vec![pseudo.clone()],
            ..Compound::default()
        }],
        combinators: Vec::new(),
    };
    shares(state_flags(&alone), states)
}

/// Whether `a` and `b` hold a state in common.
fn shares(a: States, b: States) -> bool {
    a.without(b) != a
}

/// The selectors of every `:has()` in `selector`, nested ones included.
fn relatives_of(selector: &Selector) -> Vec<Selector> {
    selector.compounds.iter().flat_map(relatives_in).collect()
}

fn relatives_in(compound: &Compound) -> Vec<Selector> {
    let mut out = Vec::new();
    for pseudo in &compound.pseudo_classes {
        match pseudo {
            PseudoClass::Has(relatives) => {
                for relative in relatives {
                    out.push(relative.selector.clone());
                    out.extend(relatives_of(&relative.selector));
                }
            }
            PseudoClass::Not(list)
            | PseudoClass::Is(list)
            | PseudoClass::Where(list)
            | PseudoClass::Global(list) => out.extend(list.iter().flat_map(relatives_of)),
            _ => {}
        }
    }
    out
}
