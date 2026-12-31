//! One node-free instance being styled (`instance_restyle.rs`): its
//! template elements' attributes as their nodes would hold them, composed
//! at the first element styled one by one, so an instance whose every
//! element takes kept styles (`instance_restyle_share.rs`) composes none.

use vapors_dom::NodeId;
use vapors_dom::instance::{Template, TemplateKind};

use crate::dom_keyed::instance::Instance;
use crate::dom_keyed::instance::view::{ViewElement, view_elements};
use crate::error::ElementError;
use crate::keyed_texts::KeyedTexts;

/// One node-free instance being styled (`style_elements`).
pub(crate) struct Row<'i> {
    pub(crate) root: NodeId,
    pub(crate) instance: &'i Instance,
    /// Its template elements' attributes and whether it is interactive,
    /// once composed.
    views: Option<(Vec<Option<ViewElement>>, bool)>,
    /// Whether its template is interactive, when the template decided
    /// it (`instance_restyle_share.rs`).
    decided: Option<bool>,
}

impl<'i> Row<'i> {
    /// `instance`, rooted at `root`, its attributes not yet composed;
    /// `decided`, whether its template is interactive when the template
    /// decided it.
    pub(crate) fn new(root: NodeId, instance: &'i Instance, decided: Option<bool>) -> Self {
        Self {
            root,
            instance,
            views: None,
            decided,
        }
    }

    /// Composes the template elements' attributes, at the first element
    /// that needs them.
    ///
    /// # Errors
    /// The toggle or binding refusal the node-by-node mount would meet.
    pub(crate) fn compose(&mut self, texts: &mut KeyedTexts) -> Result<(), ElementError> {
        if self.views.is_some() {
            return Ok(());
        }
        let template = self.instance.template();
        let elements = view_elements(template, self.instance.record(), |key| {
            texts.compact_of(key)
        })
        .map_err(ElementError::Refused)?;
        let interactive = holds_interactive(template, &elements);
        assert!(
            self.decided.is_none_or(|decided| decided == interactive),
            "the rows of {} differ in whether they are interactive, which the template decides (instance_restyle_share.rs)",
            template.site
        );
        self.views = Some((elements, interactive));
        Ok(())
    }

    /// The composed attributes, and whether the instance is interactive.
    pub(crate) fn views(&self) -> (&[Option<ViewElement>], bool) {
        let (elements, interactive) = self.views.as_ref().expect("composed before it is read");
        (elements, *interactive)
    }
}

/// Whether a template element of `template` below its root, with the
/// attributes `elements` gives it, is a control or can take focus
/// (`focus.rs`): states then reach it that no other template element
/// takes. The root is a node, and takes its own.
fn holds_interactive(template: &Template, elements: &[Option<ViewElement>]) -> bool {
    let nodes = template.nodes.iter().zip(elements).skip(1);
    nodes.into_iter().any(|(node, element)| {
        let (TemplateKind::Element(made), Some(element)) = (&node.kind, element) else {
            return false;
        };
        let tag = made.key.tag;
        let focusable = crate::focus::focus_candidate_of(tag, |name| element.attributes.get(name));
        crate::focus::is_control(tag) || focusable
    })
}
