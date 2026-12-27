//! A cheap test of whether a selector's subject could be an element of a
//! key, by what the key fixes, before the style probe's full match
//! (`instance_risks.rs`).

use vapors_css::selector::{AttributeOperator, AttributeSelector, Selector};
use vapors_dom::StyleKey;

/// Whether `selector`'s subject could be an element of `key`, by what a
/// key fixes: its tag, its id, its classes (toggled ones included) and
/// its scope. A cheap test before the full match; never false for an
/// element the match would take.
pub(super) fn may_match(selector: &Selector, key: &StyleKey) -> bool {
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
