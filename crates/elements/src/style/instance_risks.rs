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
use vapors_css::selector::{
    AttributeOperator, AttributeSelector, Compound, Element, PseudoClass, Selector, matches,
    state_flags,
};
use vapors_css::tree::States;
use vapors_dom::StyleKey;

/// The states a template element is probed for.
#[derive(Clone, Copy)]
enum Taken {
    /// Hover and active: any template element could take them.
    Pointer,
    /// Every state, where a template element below the root is a control
    /// or can take focus (`focus.rs` `focus_candidate_of`). The instance
    /// judge admits none (it refuses interactive tags and every attribute
    /// but `class` and `style`); a hand-built template may hold one. No
    /// list of states is kept, so a state added later is probed too.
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
    /// Its selector without its pointer tests, then without every state
    /// test.
    widened: [Selector; 2],
    /// The selectors of every `:has()` in it, widened alike.
    relatives: Vec<[Selector; 2]>,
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
            widened: widen_both(&rule.selector),
            relatives: relatives.iter().map(widen_both).collect(),
        })
    }

    /// Whether any of its selectors' subjects could be an element of
    /// `key`. Widening drops pseudo-classes only, so either form answers.
    fn may_meet(&self, key: &StyleKey) -> bool {
        let mut subjects =
            std::iter::once(&self.widened[0]).chain(self.relatives.iter().map(|r| &r[0]));
        subjects.any(|selector| may_match(selector, key))
    }

    /// Whether this rule reaches `element`, which could take the states
    /// `taken`.
    fn reaches(&self, element: &impl Element, taken: Taken) -> bool {
        let form = taken as usize;
        let by_state = taken.tested_by(self.tested) && matches(&self.widened[form], element);
        by_state
            || self
                .relatives
                .iter()
                .any(|relative| matches(&relative[form], element))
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
    [
        widen(selector, Taken::Pointer),
        widen(selector, Taken::Every),
    ]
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
