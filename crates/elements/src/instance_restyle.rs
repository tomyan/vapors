//! A node-free instance's template elements styled (E712): after its
//! root, each template element in creation order, by the compiled
//! winners and the share table as a node of that key is
//! (`restyle_share.rs`), the first of each key and state held against
//! the full cascade as `restyle_compiled.rs` holds a node's; then its
//! used style, derived as a node's is. The cascade reads each one
//! through its template view (`instance_view.rs`).

use std::rc::Rc;

use vapors_dom::NodeId;

use crate::Viewport;
use crate::document::Document;
use crate::error::ElementError;
use crate::instance::{Instance, InstanceStyles};
use crate::instance_view::{StyleView, TemplateRef, view_elements};
use crate::style::{Context, Counted, ElementStyles, ShareKeyRef, Used, used};
use crate::update::environment;

/// A template element's parent styles: computed and used.
type Parent = (Option<Rc<Counted>>, Option<Rc<Used>>);

impl Document {
    /// Styles the template elements of the node-free instance rooted at
    /// `root`, whose own style is kept.
    ///
    /// # Errors
    /// A refusal its node-by-node mount would meet, or a CSS error.
    pub(crate) fn restyle_instance(
        &mut self,
        root: NodeId,
        viewport: Viewport,
    ) -> Result<(), ElementError> {
        let element = self.element_mut(root, "restyle_instance");
        let mut instance = element
            .instance
            .take()
            .expect("a node-free root holds its instance");
        let styled = self.style_template(root, &instance, viewport);
        let held = styled
            .as_ref()
            .map_or_else(|_| InstanceStyles::default(), Clone::clone);
        instance.styles = held;
        self.element_mut(root, "restyle_instance").instance = Some(instance);
        styled.map(|_| ())
    }

    fn style_template(
        &mut self,
        root: NodeId,
        instance: &Instance,
        viewport: Viewport,
    ) -> Result<InstanceStyles, ElementError> {
        let texts = &mut self.keyed_texts;
        let elements = view_elements(instance.template, &instance.record, |key| texts.of(key))
            .map_err(ElementError::Refused)?;
        let kept = self.kept.as_ref().expect("restyle sets it");
        let root_parent: Parent = (kept.styles.rc(root).cloned(), kept.used.get(&root).cloned());
        let mut styles = InstanceStyles::sized(instance.template.nodes.len());
        for (index, node) in instance.template.nodes.iter().enumerate().skip(1) {
            if elements[index].is_none() {
                continue;
            }
            let parent = usize::from(node.parent.expect("a template node under the root"));
            let parent = if parent == 0 {
                root_parent.clone()
            } else {
                styles.parent(parent)
            };
            let view = TemplateRef {
                arena: &self.arena,
                root,
                template: instance.template,
                record: &instance.record,
                elements: &elements,
                index: u16::try_from(index).expect("a template's nodes fit u16"),
            };
            let style = self.template_style(view, parent.0.clone(), viewport)?;
            let derived = self.template_used(&style, &parent, viewport)?;
            styles.set(index, style, derived);
        }
        Ok(styles)
    }

    /// One template element's computed style: the share table's, or
    /// computed and put there.
    fn template_style(
        &mut self,
        view: TemplateRef<'_>,
        parent: Option<Rc<Counted>>,
        viewport: Viewport,
    ) -> Result<Rc<Counted>, ElementError> {
        let key = view.key();
        let Some(winners) = key.winners.compiled() else {
            return self.full_view_style(view, parent.as_deref(), viewport);
        };
        if !self.shareable(key)? {
            return self.compiled_view_style(view, winners, parent.as_deref(), viewport);
        }
        let element = view.element();
        let share_key = ShareKeyRef {
            key: std::ptr::from_ref(key) as usize,
            parent: parent.as_ref().map_or(0, |p| Rc::as_ptr(p) as usize),
            states: vapors_css::tree::States::NONE,
            toggles: element.toggles,
            bound: &element.bound,
            attributes: &element.attributes,
            selected: self.sheets.selected_attributes(),
        };
        let kept = self.kept.as_ref().expect("restyle sets it");
        if let Some(style) = kept.shared.take(&share_key) {
            return Ok(style);
        }
        let share_key = share_key.owned();
        let style = self.compiled_view_style(view, winners, parent.as_deref(), viewport)?;
        let kept = self.kept.as_mut().expect("restyle sets it");
        kept.shared.insert(share_key, Rc::clone(&style), parent);
        Ok(style)
    }

    /// The compiled winners' style, the first of each key held against
    /// the full cascade's: a difference refuses the key, as a node's
    /// does (`restyle_compiled.rs` `verify`).
    fn compiled_view_style(
        &mut self,
        view: TemplateRef<'_>,
        winners: &vapors_dom::KeyWinners,
        parent: Option<&Counted>,
        viewport: Viewport,
    ) -> Result<Rc<Counted>, ElementError> {
        let key = view.key();
        let (rules, _) = self.compiled_key(key, winners)?;
        let env = environment(viewport);
        let element = StyleView::Template(view);
        let style =
            (self.sheets).compute_compiled_view(&element, parent.map(|p| &**p), (&env, &rules))?;
        let full = self
            .sheets
            .compute_view(&element, parent.map(|p| &**p), &env)?;
        if style != full {
            let why = format!(
                "the compiled winners of <{}> at {} differ from the cascade's for a node-free instance's element",
                key.tag, key.site
            );
            self.refuse_key(key, &why);
            return Err(ElementError::Refused(why));
        }
        let kept = self.kept.as_ref().expect("restyle sets it");
        Ok(kept.styles.alloc(style))
    }

    fn full_view_style(
        &mut self,
        view: TemplateRef<'_>,
        parent: Option<&Counted>,
        viewport: Viewport,
    ) -> Result<Rc<Counted>, ElementError> {
        let env = environment(viewport);
        let style =
            self.sheets
                .compute_view(&StyleView::Template(view), parent.map(|p| &**p), &env)?;
        let kept = self.kept.as_ref().expect("restyle sets it");
        Ok(kept.styles.alloc(style))
    }

    /// A template element's used style, derived as a plain element's is
    /// (`restyle_used.rs` `context`): no template tag is a field,
    /// surface or the root.
    fn template_used(
        &self,
        style: &Rc<Counted>,
        (parent, parent_used): &Parent,
        viewport: Viewport,
    ) -> Result<Rc<Used>, ElementError> {
        let kept = self.kept.as_ref().expect("restyle sets it");
        let context = Context {
            initial: &kept.initial,
            flex_item: parent_used
                .as_ref()
                .is_some_and(|p| crate::restyle_used::blockifies(p.layout.display)),
            in_inline: parent_used.as_ref().is_some_and(|p| p.inline),
            to_viewport: false,
            scale: viewport.scale,
            text_like_field: false,
            number_field: false,
            surface: false,
            range: false,
        };
        let styles = ElementStyles {
            own: style,
            parent: parent.as_deref().map(|p| &**p),
        };
        used(styles, &context).map(Rc::new).map_err(|refusals| {
            ElementError::Refused(format!(
                "a node-free instance's element refuses its style: {refusals:?}; its node-by-node mount would show the refusal"
            ))
        })
    }
}
