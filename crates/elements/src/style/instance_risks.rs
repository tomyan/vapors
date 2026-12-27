//! The rules a node-free instance's template element cannot answer
//! (E712 D1): one that tests a state the element could take (hover or
//! active; focus too where a template element can take focus) and
//! matches it with its state tests removed, and one whose `:has()`
//! could find the element. Removing a test only widens a match, so the
//! refusal never misses an element a rule reaches; it also refuses a
//! rule on the root's state that reaches a member (`.row:hover .cell`),
//! which the root, a node, could answer: a known over-refusal. A refused
//! instance mounts node by node, where every rule is answered.

use vapors_css::ast::Stylesheet;
use vapors_css::selector::{Compound, Element, PseudoClass, Selector, matches, state_flags};
use vapors_css::tree::States;
use vapors_dom::StyleKey;

/// The states a template element would take from the pointer, which it
/// never does; the other states are a form control's, and no template
/// tag the instance judge admits is one.
const POINTER: States = States::HOVER.union(States::ACTIVE);

/// The states focus gives: tested only where a template element can take
/// focus (`focus.rs` `focus_candidate_of`), which the instance judge
/// admits none to (it refuses interactive tags and every attribute but
/// `class` and `style`); a hand-built template may hold one.
const FOCUS: States = States::FOCUS
    .union(States::FOCUS_VISIBLE)
    .union(States::FOCUS_WITHIN);

/// Every rule added so far that tests a pointer or focus state or holds
/// `:has()`.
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
    /// Its selector without its pointer tests, then without its pointer
    /// and focus tests.
    widened: [Selector; 2],
    /// The selectors of every `:has()` in it, widened alike.
    relatives: Vec<[Selector; 2]>,
}

impl InstanceRisks {
    /// These risks and `sheet`'s.
    pub(crate) fn with(mut self, sheet: &Stylesheet) -> Self {
        self.risks.extend(sheet.rules.iter().filter_map(|rule| {
            let tested = state_flags(&rule.selector);
            let reads = shares(tested, POINTER.union(FOCUS));
            let relatives = relatives_of(&rule.selector);
            (reads || !relatives.is_empty()).then(|| Risk {
                named: vapors_css::serialize::component_values(&rule.prelude)
                    .trim()
                    .to_owned(),
                tested,
                widened: widen_both(&rule.selector),
                relatives: relatives.iter().map(widen_both).collect(),
            })
        }));
        self
    }

    /// Why `element`, a template element of `key`, cannot be answered
    /// without a node, if a rule says so; `focusable`, whether one of its
    /// instance's template elements can take focus.
    pub(crate) fn refusal(
        &self,
        element: &impl Element,
        key: &StyleKey,
        focusable: bool,
    ) -> Option<String> {
        let (taken, form) = if focusable {
            (POINTER.union(FOCUS), 1)
        } else {
            (POINTER, 0)
        };
        self.risks
            .iter()
            .find_map(|risk| risk.refusal(element, key, taken, form))
    }
}

impl Risk {
    fn refusal(
        &self,
        element: &impl Element,
        key: &StyleKey,
        taken: States,
        form: usize,
    ) -> Option<String> {
        let reaches = |selector: &Selector| may_match(selector, key) && matches(selector, element);
        if shares(self.tested, taken) && reaches(&self.widened[form]) {
            return Some(self.refused("it tests a state the element would take (hover, active, or focus where it can take focus)"));
        }
        let found = self
            .relatives
            .iter()
            .any(|relative| reaches(&relative[form]));
        found.then(|| self.refused("its :has() can find the element"))
    }

    fn refused(&self, why: &str) -> String {
        format!(
            "a node-free instance's element is reached by the rule `{}`: {why}, which a template element cannot answer; mount it node by node (the instance judge's rule D1)",
            self.named
        )
    }
}

/// Whether `selector`'s subject could be an element of `key`, by what a
/// key fixes: its tag, its classes (toggled ones included) and its
/// scope. A cheap test before the full match; never false for an
/// element the match would take.
fn may_match(selector: &Selector, key: &StyleKey) -> bool {
    let subject = selector
        .compounds
        .last()
        .expect("a selector has a compound");
    let tag = subject
        .tag
        .as_deref()
        .is_none_or(|tag| tag == "*" || tag == key.tag);
    let has = |class: &String| {
        key.classes.contains(&class.as_str()) || key.toggles.contains(&class.as_str())
    };
    let scoped = subject.attributes.iter().all(|attribute| {
        attribute.name != vapors_dom::SCOPE_ATTRIBUTE
            || attribute.operator != vapors_css::selector::AttributeOperator::Equals
            || key.scope == Some(attribute.value.as_str())
    });
    tag && subject.id.is_none() && subject.classes.iter().all(has) && scoped
}

/// `selector` without its pointer tests, then without its pointer and
/// focus tests.
fn widen_both(selector: &Selector) -> [Selector; 2] {
    [
        widen(selector, POINTER),
        widen(selector, POINTER.union(FOCUS)),
    ]
}

/// `selector` with every pseudo-class that tests one of `states`, or
/// holds a selector that does, removed: what it matches whatever state
/// the elements are in, and more.
fn widen(selector: &Selector, states: States) -> Selector {
    let mut widened = selector.clone();
    for compound in &mut widened.compounds {
        compound
            .pseudo_classes
            .retain(|pseudo| !pseudo_tests(pseudo, states));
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
