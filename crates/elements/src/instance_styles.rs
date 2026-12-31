//! A node-free instance's styles: its template elements' computed and
//! used styles, set by the restyle (`instance_restyle.rs`) and read by
//! layout and paint in place of each element's own.

use std::rc::Rc;

use crate::style::{Counted, Used};

/// A node-free instance's template elements' computed and used styles,
/// by template index; `None` for a text node.
#[derive(Clone, Default)]
pub(crate) struct InstanceStyles {
    computed: Vec<Option<Rc<Counted>>>,
    used: Vec<Option<Rc<Used>>>,
}

impl InstanceStyles {
    pub(crate) fn sized(nodes: usize) -> Self {
        Self {
            computed: vec![None; nodes],
            used: vec![None; nodes],
        }
    }

    pub(crate) fn set(&mut self, index: usize, computed: Rc<Counted>, used: Rc<Used>) {
        self.computed[index] = Some(computed);
        self.used[index] = Some(used);
    }

    /// The styles of the template element at `index`, a parent.
    pub(crate) fn parent(&self, index: usize) -> (Option<Rc<Counted>>, Option<Rc<Used>>) {
        (self.computed[index].clone(), self.used[index].clone())
    }

    /// Whether every element of `template` has its computed and used
    /// style: not before the row's first restyle, nor after a refused one.
    pub(crate) fn full(&self, template: &vapors_dom::instance::Template) -> bool {
        let element = |(_, node): &(usize, &vapors_dom::instance::TemplateNode)| {
            matches!(node.kind, vapors_dom::instance::TemplateKind::Element(_))
        };
        (template.nodes.iter().enumerate().skip(1))
            .filter(element)
            .all(|(index, _)| self.computed(index).is_some() && self.used(index).is_some())
    }

    /// The computed style of the template element at `index`.
    pub(crate) fn computed(&self, index: usize) -> Option<&Rc<Counted>> {
        self.computed.get(index)?.as_ref()
    }

    /// The used style of the template element at `index`.
    pub(crate) fn used(&self, index: usize) -> Option<&Rc<Used>> {
        self.used.get(index)?.as_ref()
    }

    /// Whether every template element's used style is `other`'s, by
    /// pointer and then by value: the used style is what layout and paint
    /// read, so a change only to the computed style (a custom property)
    /// moves no box. A computed style is far larger to compare.
    pub(crate) fn same_as(&self, other: &Self) -> bool {
        let same = |(a, b): (&Option<Rc<Used>>, &Option<Rc<Used>>)| match (a, b) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b) || a == b,
            (a, b) => a.is_none() && b.is_none(),
        };
        self.used.len() == other.used.len() && self.used.iter().zip(&other.used).all(same)
    }

    /// Whether every template element's used and computed style is
    /// `other`'s, by pointer and then by value: what the instance can be
    /// kept with, since `Document::computed_style` reads the computed
    /// style, custom properties included. The computed styles are
    /// compared only when the used ones are equal.
    pub(crate) fn same_in_full(&self, other: &Self) -> bool {
        let same = |(a, b): (&Option<Rc<Counted>>, &Option<Rc<Counted>>)| match (a, b) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b) || ***a == ***b,
            (a, b) => a.is_none() && b.is_none(),
        };
        self.same_as(other)
            && self.computed.len() == other.computed.len()
            && self.computed.iter().zip(&other.computed).all(same)
    }
}
