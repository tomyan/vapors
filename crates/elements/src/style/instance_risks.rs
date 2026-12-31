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

use std::cell::RefCell;
use std::collections::HashMap;

use vapors_css::ast::{Rule, Stylesheet};
use vapors_css::selector::{Compound, Element, PseudoClass, Selector, matches, state_flags};

use super::instance_subject::may_match;
use vapors_css::tree::States;
use vapors_dom::StyleKey;

/// The states a template element is probed for.
#[derive(Clone, Copy)]
enum Taken {
    /// Hover and active: any template element could take them.
    Pointer,
    /// Every state, where a template element below the root is a control
    /// or can take focus (`focus.rs` `focus_candidate_of`). No compact
    /// row holds one: the instance judge refuses interactive tags and
    /// every attribute but `class` and `style`, and the compact mount
    /// refuses a member's tag that is not plain and any attribute its key
    /// carries (`instance_mount_compact.rs` `member_clause`), so this is
    /// a defence no mount reaches. No list of states is kept, so a state
    /// added later is probed too.
    Every,
}

impl Taken {
    /// Whether a selector testing `states` tests one of these.
    fn tested_by(self, states: States) -> bool {
        match self {
            Self::Pointer => states.without(States::HOVER.union(States::ACTIVE)) != states,
            Self::Every => states != States::NONE,
        }
    }
}

/// Every rule added so far that tests a state or holds `:has()`, and,
/// per key asked about, those whose subjects could be its elements.
#[derive(Clone, Debug, Default)]
pub(crate) struct InstanceRisks {
    risks: Vec<Risk>,
    /// The indices in `risks` whose selectors pass [`may_match`] for a
    /// key, by the key's address. Only [`InstanceRisks::with`] changes
    /// `risks`, and it drops these; the sheets are only added to (a scope
    /// added again with other text is refused, `style/mod.rs`
    /// `add_new_scoped`).
    by_key: RefCell<HashMap<usize, Vec<usize>>>,
}

#[derive(Clone, Debug)]
struct Risk {
    /// The rule's selector as written, for the refusal.
    named: String,
    /// Every state it tests.
    tested: States,
    /// Its selector widened for each kind of member.
    widened: Widened,
    /// The selectors of every `:has()` in it, widened alike.
    relatives: Vec<Widened>,
}

/// A selector without the tests of the states each kind of member could
/// take.
#[derive(Clone, Debug)]
struct Widened {
    /// Without its pointer tests.
    pointer: Selector,
    /// Without every state test.
    every: Selector,
}

impl Widened {
    fn of(selector: &Selector) -> Self {
        Self {
            pointer: widen(selector, Taken::Pointer),
            every: widen(selector, Taken::Every),
        }
    }

    /// The form for a member that could take the states `taken`.
    fn for_taken(&self, taken: Taken) -> &Selector {
        match taken {
            Taken::Pointer => &self.pointer,
            Taken::Every => &self.every,
        }
    }
}

impl InstanceRisks {
    /// These risks and `sheet`'s; what was remembered per key is dropped.
    pub(crate) fn with(mut self, sheet: &Stylesheet) -> Self {
        self.risks.extend(sheet.rules.iter().filter_map(Risk::of));
        self.by_key.get_mut().clear();
        self
    }

    /// Why `element`, a template element of `key`, cannot be answered
    /// without a node, naming every rule that reaches it, if one does;
    /// `interactive`, whether a template element of its instance below
    /// the root is a control or can take focus.
    pub(crate) fn refusal(
        &self,
        element: &impl Element,
        key: &'static StyleKey,
        interactive: bool,
    ) -> Option<String> {
        let taken = if interactive {
            Taken::Every
        } else {
            Taken::Pointer
        };
        let mut by_key = self.by_key.borrow_mut();
        let address = std::ptr::from_ref(key) as usize;
        let candidates = by_key.entry(address).or_insert_with(|| self.meeting(key));
        let reaching = candidates.iter().map(|&at| &self.risks[at]);
        let named: Vec<String> = (reaching.filter(|risk| risk.reaches(element, taken)))
            .map(|risk| format!("`{}`", risk.named))
            .collect();
        (!named.is_empty()).then(|| refused(&named))
    }

    /// Whether no risk can reach an element of `key` that could take the
    /// states an `interactive` instance's elements take, whatever the
    /// element holds: each risk whose selector could find one tests none
    /// of those states and holds no `:has()`.
    pub(crate) fn never_reach(&self, key: &'static StyleKey, interactive: bool) -> bool {
        let taken = if interactive {
            Taken::Every
        } else {
            Taken::Pointer
        };
        let mut by_key = self.by_key.borrow_mut();
        let address = std::ptr::from_ref(key) as usize;
        let candidates = by_key.entry(address).or_insert_with(|| self.meeting(key));
        let risks = candidates.iter().map(|&at| &self.risks[at]);
        risks
            .into_iter()
            .all(|risk| risk.relatives.is_empty() && !taken.tested_by(risk.tested))
    }

    /// The indices of the risks whose selectors could find an element of
    /// `key`.
    fn meeting(&self, key: &StyleKey) -> Vec<usize> {
        let meets = |(_, risk): &(usize, &Risk)| risk.may_meet(key);
        self.risks
            .iter()
            .enumerate()
            .filter(meets)
            .map(|(at, _)| at)
            .collect()
    }
}

/// The refusal naming the rules `named`.
fn refused(named: &[String]) -> String {
    format!(
        "a node-free instance's element is reached by the rules {}: each tests a state the element would take as a node, or finds it by :has(), which a template element cannot answer; mount the instance node by node",
        named.join(", ")
    )
}

impl Risk {
    /// `rule` as a risk, when it tests a state or holds `:has()`.
    fn of(rule: &Rule) -> Option<Self> {
        let tested = state_flags(&rule.selector);
        let relatives = relatives_of(&rule.selector);
        let risky = tested != States::NONE || !relatives.is_empty();
        risky.then(|| Self {
            named: vapors_css::serialize::component_values(&rule.prelude)
                .trim()
                .to_owned(),
            tested,
            widened: Widened::of(&rule.selector),
            relatives: relatives.iter().map(Widened::of).collect(),
        })
    }

    /// Whether any of its selectors' subjects could be an element of
    /// `key`. Widening drops pseudo-classes only, so either form answers.
    fn may_meet(&self, key: &StyleKey) -> bool {
        let relatives = self.relatives.iter().map(|relative| &relative.pointer);
        let mut subjects = std::iter::once(&self.widened.pointer).chain(relatives);
        subjects.any(|selector| may_match(selector, key))
    }

    /// Whether this rule reaches `element`, which could take the states
    /// `taken`.
    fn reaches(&self, element: &impl Element, taken: Taken) -> bool {
        let found = |widened: &Widened| matches(widened.for_taken(taken), element);
        let by_state = taken.tested_by(self.tested) && found(&self.widened);
        by_state || self.relatives.iter().any(found)
    }
}

/// `selector` with every pseudo-class that tests one of `taken`'s
/// states, or holds a selector that does, removed: what it matches
/// whatever state the elements are in, and more.
fn widen(selector: &Selector, taken: Taken) -> Selector {
    let mut widened = selector.clone();
    for compound in &mut widened.compounds {
        (compound.pseudo_classes).retain(|pseudo| !taken.tested_by(pseudo_states(pseudo)));
    }
    widened
}

/// Every state `pseudo` tests, itself or in a selector it holds.
fn pseudo_states(pseudo: &PseudoClass) -> States {
    let alone = Selector {
        compounds: vec![Compound {
            pseudo_classes: vec![pseudo.clone()],
            ..Compound::default()
        }],
        combinators: Vec::new(),
    };
    state_flags(&alone)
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

#[cfg(test)]
#[path = "instance_risks_tests.rs"]
mod tests;
