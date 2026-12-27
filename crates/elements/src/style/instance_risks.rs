//! The rules a node-free instance's template element cannot answer
//! (E712 D1): one whose match on the element turns on the element's
//! pointer state (hover, active), which a template element never takes, and
//! one whose `:has()` could find the element, which no ancestor's
//! match sees. A template element either rule reaches is refused by
//! name; its instance mounts node by node, where both are answered.

use vapors_css::ast::Stylesheet;
use vapors_css::selector::{Compound, Element, PseudoClass, Selector, matches, state_flags};
use vapors_css::tree::States;

/// The states a template element would take from the pointer, which it
/// never does. Focus states are not among them: no template element can
/// take focus (the instance judge refuses interactive tags and every
/// attribute but `class` and `style`, `tabindex` with them), nor hold a
/// focused descendant, all of its descendants being template elements;
/// the other states are a form control's, and no template tag is one.
const TAKEN: [States; 2] = [States::HOVER, States::ACTIVE];

/// Every rule added so far that reads a taken state or holds `:has()`.
#[derive(Clone, Debug, Default)]
pub(crate) struct InstanceRisks {
    risks: Vec<Risk>,
}

#[derive(Clone, Debug)]
struct Risk {
    /// The rule's selector as written, for the refusal.
    named: String,
    selector: Selector,
    /// The taken states it tests, each alone.
    taken: Vec<States>,
    /// The selectors of every `:has()` in it.
    relatives: Vec<Selector>,
}

impl InstanceRisks {
    /// These risks and `sheet`'s.
    pub(crate) fn with(mut self, sheet: &Stylesheet) -> Self {
        self.risks.extend(sheet.rules.iter().filter_map(|rule| {
            let tested = state_flags(&rule.selector);
            let taken: Vec<States> = TAKEN.into_iter().filter(|s| tested.contains(*s)).collect();
            let relatives = relatives_of(&rule.selector);
            (!taken.is_empty() || !relatives.is_empty()).then(|| Risk {
                named: vapors_css::serialize::component_values(&rule.prelude)
                    .trim()
                    .to_owned(),
                selector: rule.selector.clone(),
                taken,
                relatives,
            })
        }));
        self
    }

    /// Why `element` cannot be answered without a node, if a rule says
    /// so: `in_state` is the element with its template elements taking
    /// the states given.
    pub(crate) fn refusal<E: Element>(&self, in_state: impl Fn(States) -> E) -> Option<String> {
        self.risks.iter().find_map(|risk| risk.refusal(&in_state))
    }
}

impl Risk {
    fn refusal<E: Element>(&self, in_state: &impl Fn(States) -> E) -> Option<String> {
        let states = subsets(&self.taken);
        let outcomes: Vec<bool> = states
            .iter()
            .map(|s| matches(&self.selector, &in_state(*s)))
            .collect();
        if outcomes.iter().any(|o| *o != outcomes[0]) {
            return Some(self.refused("its match turns on the element's hover or active state"));
        }
        let found = self.relatives.iter().any(|relative| {
            let taken = TAKEN
                .into_iter()
                .filter(|s| state_flags(relative).contains(*s));
            subsets(&taken.collect::<Vec<_>>())
                .iter()
                .any(|s| matches(relative, &in_state(*s)))
        });
        found.then(|| self.refused("its :has() can find the element"))
    }

    fn refused(&self, why: &str) -> String {
        format!(
            "a node-free instance's element is reached by the rule `{}`: {why}, which a template element cannot answer; mount it node by node (the instance judge's rule D1)",
            self.named
        )
    }
}

/// Every union of `taken`'s states, none included.
fn subsets(taken: &[States]) -> Vec<States> {
    taken.iter().fold(vec![States::NONE], |all, state| {
        all.iter().flat_map(|s| [*s, s.union(*state)]).collect()
    })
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
