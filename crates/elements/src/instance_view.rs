//! A node-free instance's elements as the CSS crate sees them (E712):
//! each template element answers from its `StyleKey` and the instance's
//! record, with the attributes the node-by-node mount would give it
//! (`class` by its toggles, `style` by its bindings, composed by the
//! key's own functions as `toggle_classes` and `bind_style` compose
//! them), and the instance's root and everything above it answer as
//! the arena's elements. The cascade, compiled or full, then runs on a
//! template element as it runs on a node.

use vapors_css::selector::Element as CssElement;
use vapors_css::tree::States;
use vapors_dom::instance::{Record, Template, TemplateElement, TemplateKind};
use vapors_dom::{BoundProperty, NodeId};

use crate::arena::Arena;
use crate::attributes::Attributes;
use crate::css_element::ElementRef;

/// What a template element of one instance holds that its node would.
#[derive(Clone, Debug)]
pub(crate) struct ViewElement {
    pub(crate) attributes: Attributes,
    pub(crate) toggles: u64,
    /// Its `style:` bindings' declarations, in property order.
    pub(crate) bound: Vec<(BoundProperty, String)>,
}

/// One instance's template elements, by template index (`None` for a
/// text node), with the attributes `keyed` gives each key.
///
/// # Errors
/// The toggle or binding refusal the node-by-node mount would meet.
pub(crate) fn view_elements(
    template: &Template,
    record: &Record,
    mut keyed: impl FnMut(&'static vapors_dom::StyleKey) -> Attributes,
) -> Result<Vec<Option<ViewElement>>, String> {
    let mut element = |element: &TemplateElement| view_element(keyed(element.key), element, record);
    (template.nodes.iter())
        .map(|node| match &node.kind {
            TemplateKind::Element(found) => element(found).map(Some),
            TemplateKind::Literal(_) | TemplateKind::Hole(_) => Ok(None),
        })
        .collect()
}

fn view_element(
    mut attributes: Attributes,
    element: &TemplateElement,
    record: &Record,
) -> Result<ViewElement, String> {
    let key = element.key;
    let toggles: Vec<(&str, bool)> = (element.toggles.iter())
        .map(|&(class, slot)| (class, record.toggle(slot)))
        .collect();
    let mask = key.toggled(0, &toggles)?;
    if mask != 0 {
        attributes.set("class", key.class_attribute(mask));
    }
    let mut bound = Vec::with_capacity(element.bound.len());
    for &(property, slot) in element.bound {
        bound.push((
            property,
            key.bound_declaration(property, record.bound(slot))?,
        ));
    }
    bound.sort_by_key(|(property, _)| *property);
    if !bound.is_empty() {
        let texts = bound.iter().map(|(_, text)| text.as_str());
        let style: Vec<&str> = key.style.into_iter().chain(texts).collect();
        attributes.set("style", style.join("; "));
    }
    Ok(ViewElement {
        attributes,
        toggles: mask,
        bound,
    })
}

/// An element as the cascade sees it: an arena node, or a template
/// element of a node-free instance.
#[derive(Clone, Copy)]
pub(crate) enum StyleView<'a> {
    Node(ElementRef<'a>),
    Template(TemplateRef<'a>),
}

/// A template element of the node-free instance rooted at `root`.
#[derive(Clone, Copy)]
pub(crate) struct TemplateRef<'a> {
    pub(crate) arena: &'a Arena,
    pub(crate) root: NodeId,
    pub(crate) template: &'static Template,
    pub(crate) record: &'a Record,
    pub(crate) elements: &'a [Option<ViewElement>],
    pub(crate) index: u16,
    /// The states its template elements report: none, as they take
    /// none, but for a probe of the rules that would read them
    /// (`style/instance_risks.rs`).
    pub(crate) states: States,
}

impl PartialEq for StyleView<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Node(a), Self::Node(b)) => a == b,
            (Self::Template(a), Self::Template(b)) => a.root == b.root && a.index == b.index,
            _ => false,
        }
    }
}

impl<'a> TemplateRef<'a> {
    fn at(self, index: u16) -> Self {
        Self { index, ..self }
    }

    pub(crate) fn element(&self) -> &'a ViewElement {
        self.elements[usize::from(self.index)]
            .as_ref()
            .expect("a TemplateRef is made only for template elements")
    }

    pub(crate) fn key(&self) -> &'static vapors_dom::StyleKey {
        match &self.template.nodes[usize::from(self.index)].kind {
            TemplateKind::Element(element) => element.key,
            _ => unreachable!("a TemplateRef is made only for template elements"),
        }
    }

    fn parent_of(&self, index: u16) -> Option<u16> {
        self.template.nodes[usize::from(index)].parent
    }

    /// The template indices of `parent`'s children, in order.
    fn children_of(&self, parent: u16) -> impl Iterator<Item = u16> + '_ {
        let count = u16::try_from(self.template.nodes.len()).expect("a template's nodes fit u16");
        (1..count).filter(move |&index| self.parent_of(index) == Some(parent))
    }

    fn is_element(&self, index: u16) -> bool {
        matches!(
            self.template.nodes[usize::from(index)].kind,
            TemplateKind::Element(_)
        )
    }

    /// The text a text node shows: its literal or its hole's.
    fn text_of(&self, index: u16) -> Option<&'a str> {
        match &self.template.nodes[usize::from(index)].kind {
            TemplateKind::Literal(text) => Some(text),
            TemplateKind::Hole(slot) => Some(self.record.text(*slot)),
            TemplateKind::Element(_) => None,
        }
    }

    /// The first element child of `parent`, as a view.
    fn first_element_of(self, parent: u16) -> Option<StyleView<'a>> {
        let first = self
            .children_of(parent)
            .find(|&index| self.is_element(index));
        first.map(|index| StyleView::Template(self.at(index)))
    }

    /// Whether `parent` has no element children and no text with
    /// characters, as `ElementRef::is_empty` reads a node.
    fn empty_at(&self, parent: u16) -> bool {
        self.children_of(parent)
            .all(|index| self.text_of(index).is_some_and(str::is_empty))
    }

    fn sibling(self, step: fn(&[u16], usize) -> Option<usize>) -> Option<StyleView<'a>> {
        let parent = self
            .parent_of(self.index)
            .expect("a template element under the root");
        let elements: Vec<u16> = (self.children_of(parent))
            .filter(|&index| self.is_element(index))
            .collect();
        let at = elements.iter().position(|&index| index == self.index)?;
        let index = elements[step(&elements, at)?];
        Some(StyleView::Template(self.at(index)))
    }
}

/// Whether a node-free instance's root shows no children: no template
/// node under it but text nodes with no characters (`:empty` on the
/// root, as `ElementRef::is_empty` reads its node).
pub(crate) fn template_empty(template: &Template, record: &Record) -> bool {
    (template.nodes.iter().skip(1))
        .filter(|node| node.parent == Some(0))
        .all(|node| match &node.kind {
            TemplateKind::Literal(text) => text.is_empty(),
            TemplateKind::Hole(slot) => record.text(*slot).is_empty(),
            TemplateKind::Element(_) => false,
        })
}

impl<'a> StyleView<'a> {
    fn node(arena: &'a Arena, node: NodeId) -> Self {
        Self::Node(ElementRef::new(arena, node))
    }
}

impl CssElement for StyleView<'_> {
    fn tag_name(&self) -> &str {
        match self {
            Self::Node(node) => node.tag_name(),
            Self::Template(view) => view.key().tag,
        }
    }

    fn id(&self) -> Option<&str> {
        self.attribute("id")
    }

    fn has_class(&self, class: &str) -> bool {
        self.class_names().contains(&class)
    }

    fn class_names(&self) -> Vec<&str> {
        let class = self.attribute("class");
        class
            .into_iter()
            .flat_map(str::split_ascii_whitespace)
            .collect()
    }

    fn attribute(&self, name: &str) -> Option<&str> {
        match self {
            Self::Node(node) => node.attribute(name),
            Self::Template(view) => view.element().attributes.get(name),
        }
    }

    fn parent(&self) -> Option<Self> {
        match self {
            Self::Node(node) => node.parent().map(Self::Node),
            Self::Template(view) => match view.parent_of(view.index) {
                Some(0) | None => Some(Self::node(view.arena, view.root)),
                Some(parent) => Some(Self::Template(view.at(parent))),
            },
        }
    }

    fn previous_sibling(&self) -> Option<Self> {
        match self {
            Self::Node(node) => node.previous_sibling().map(Self::Node),
            Self::Template(view) => view.sibling(|_, at| at.checked_sub(1)),
        }
    }

    fn next_sibling(&self) -> Option<Self> {
        match self {
            Self::Node(node) => node.next_sibling().map(Self::Node),
            Self::Template(view) => view.sibling(|all, at| (at + 1 < all.len()).then_some(at + 1)),
        }
    }

    fn first_child(&self) -> Option<Self> {
        match self {
            Self::Node(node) => node.first_child().map(Self::Node),
            Self::Template(view) => view.first_element_of(view.index),
        }
    }

    fn is_empty(&self) -> bool {
        match self {
            Self::Node(node) => node.is_empty(),
            Self::Template(view) => view.empty_at(view.index),
        }
    }

    /// A template element takes no pointer or focus state: it cannot
    /// take focus, and one a rule reading its hover or active state
    /// reaches is refused when styled (`style/instance_risks.rs`), so
    /// none but that probe reports one.
    fn states(&self) -> States {
        match self {
            Self::Node(node) => node.states(),
            Self::Template(view) => view.states,
        }
    }

    fn container_size(&self) -> Option<(f32, f32)> {
        None
    }
}
