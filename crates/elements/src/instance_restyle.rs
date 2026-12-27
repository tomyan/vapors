//! A node-free instance's template elements styled (E712): after its
//! root, each template element in creation order, by the compiled
//! winners and the share table as a node of that key is
//! (`restyle_share.rs`), the first of each key and state held against
//! the full cascade as `restyle_compiled.rs` holds a node's; then its
//! used style, derived as a node's is. The cascade reads each one
//! through its template view (`instance_view.rs`).

use std::rc::Rc;

use vapors_dom::instance::TemplateKind;
use vapors_dom::{NodeId, StyleKey};

use crate::Viewport;
use crate::document::Document;
use crate::dom_keyed::instance::view::{StyleView, TemplateRef, view_elements};
use crate::dom_keyed::instance::{Instance, InstanceStyles};
use crate::error::ElementError;
use crate::style::{Context, Counted, ElementStyles, ShareKeyRef, Used, UsedKey, used};
use crate::update::environment;

/// A template element's parent styles: computed and used.
type Parent = (Option<Rc<Counted>>, Option<Rc<Used>>);

/// How a key's elements are styled (`plan_key`).
enum Plan {
    /// No compiled winners: the full cascade.
    Full,
    Compiled {
        rules: Rc<vapors_css::cascade::CompiledRules>,
        shares: bool,
    },
}

/// A template element's style as `view_style` found it.
enum Found {
    Shared(Rc<Counted>),
    Unshared(Rc<Counted>),
    /// Computed for the share table under this key, and the state it
    /// was the first of, verified.
    Computed(
        Rc<Counted>,
        crate::style::ShareKey,
        Option<crate::style::ShareKey>,
    ),
    /// The compiled winners' style is not the full cascade's.
    Disagrees,
}

impl Document {
    /// Styles the template elements of the node-free instance rooted at
    /// `root`, whose own style is kept; whether any one's style changed.
    ///
    /// # Errors
    /// A refusal its node-by-node mount would meet, or a CSS error.
    pub(crate) fn restyle_instance(
        &mut self,
        root: NodeId,
        viewport: Viewport,
    ) -> Result<bool, ElementError> {
        let element = self.element_mut(root, "restyle_instance");
        let mut instance = element
            .instance
            .take()
            .expect("a node-free root holds its instance");
        let styled = self.style_template(root, &instance, viewport);
        let held = styled
            .as_ref()
            .map_or_else(|_| InstanceStyles::default(), Clone::clone);
        let changed = !instance.styles.same_as(&held);
        instance.styles = held;
        self.element_mut(root, "restyle_instance").instance = Some(instance);
        styled.map(|_| changed)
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
        let interactive = holds_interactive(instance.template, &elements);
        for (index, node) in instance.template.nodes.iter().enumerate().skip(1) {
            let TemplateKind::Element(element) = &node.kind else {
                continue;
            };
            #[cfg(feature = "e712-diag")]
            crate::dom_keyed::instance::ELEMENTS_STYLED.with(|n| n.set(n.get() + 1));
            let parent = usize::from(node.parent.expect("a template node under the root"));
            let parent = if parent == 0 {
                root_parent.clone()
            } else {
                styles.parent(parent)
            };
            let plan = self.plan_key(element.key)?;
            let view = TemplateRef {
                arena: &self.arena,
                root,
                template: instance.template,
                record: &instance.record,
                elements: &elements,
                index: u16::try_from(index).expect("a template's nodes fit u16"),
            };
            let probed = StyleView::Template(view);
            if let Some(why) =
                (self.sheets.instance_risks).refusal(&probed, element.key, interactive)
            {
                return Err(ElementError::Refused(why));
            }
            let found = self.view_style(view, &plan, parent.0.as_ref(), viewport)?;
            let style = self.keep_view_style(element.key, found, parent.0.clone())?;
            let derived = self.template_used(&style, &parent, viewport)?;
            styles.set(index, style, derived);
        }
        Ok(styles)
    }

    /// What `key` asks of its elements' styling: its compiled rules, and
    /// whether its elements share, decided once per `Kept` as a node's
    /// key is.
    fn plan_key(&mut self, key: &'static StyleKey) -> Result<Plan, ElementError> {
        let Some(winners) = key.winners.compiled() else {
            return Ok(Plan::Full);
        };
        let shares = self.shareable(key)?;
        let (rules, _) = self.compiled_key(key, winners)?;
        Ok(Plan::Compiled { rules, shares })
    }

    /// One template element's style: the share table's, or computed by
    /// the plan, the compiled winners held against the full cascade.
    fn view_style(
        &self,
        view: TemplateRef<'_>,
        plan: &Plan,
        parent: Option<&Rc<Counted>>,
        viewport: Viewport,
    ) -> Result<Found, ElementError> {
        let env = environment(viewport);
        let element = StyleView::Template(view);
        let parent_style = parent.map(|p| &***p);
        let kept = self.kept.as_ref().expect("restyle sets it");
        let Plan::Compiled { rules, shares } = plan else {
            let full = self.sheets.compute_view(&element, parent_style, &env)?;
            return Ok(Found::Unshared(kept.styles.alloc(full)));
        };
        let share_key = shares.then(|| {
            let held = view.element();
            ShareKeyRef {
                key: std::ptr::from_ref(view.key()) as usize,
                parent: parent.map_or(0, |p| Rc::as_ptr(p) as usize),
                states: vapors_css::tree::States::NONE,
                toggles: held.toggles,
                bound: &held.bound,
                attributes: &held.attributes,
                selected: self.sheets.selected_attributes(),
            }
        });
        if let Some(style) = share_key.as_ref().and_then(|k| kept.shared.take(k)) {
            return Ok(Found::Shared(style));
        }
        let style = (self.sheets).compute_compiled_view(&element, parent_style, (&env, rules))?;
        // the first of each key in each state is held against the full
        // cascade, as a node's is (`restyle_compiled.rs` `first_in_state`);
        // an unshared key's every element is
        let state = share_key.map(|key| key.with_parent(0));
        let seen = state.is_some_and(|state| kept.shared.verified.get(&state).is_some());
        if !seen && style != self.sheets.compute_view(&element, parent_style, &env)? {
            return Ok(Found::Disagrees);
        }
        let style = kept.styles.alloc(style);
        let first = state.filter(|_| !seen).map(ShareKeyRef::owned);
        Ok(match share_key {
            Some(key) => Found::Computed(style, key.owned(), first),
            None => Found::Unshared(style),
        })
    }

    /// The style found, kept in the share table when computed for it; a
    /// disagreement refuses the key, as a node's does
    /// (`restyle_compiled.rs` `verify`).
    fn keep_view_style(
        &mut self,
        key: &'static StyleKey,
        found: Found,
        parent: Option<Rc<Counted>>,
    ) -> Result<Rc<Counted>, ElementError> {
        match found {
            Found::Shared(style) | Found::Unshared(style) => Ok(style),
            Found::Computed(style, share_key, first) => {
                let kept = self.kept.as_mut().expect("restyle sets it");
                if let Some(state) = first {
                    kept.shared.verified.insert(state, ());
                }
                kept.shared.insert(share_key, Rc::clone(&style), parent);
                Ok(style)
            }
            Found::Disagrees => {
                let why = format!(
                    "the compiled winners of <{}> at {} differ from the cascade's for a node-free instance's element",
                    key.tag, key.site
                );
                self.refuse_key(key, &why);
                Err(ElementError::Refused(why))
            }
        }
    }

    /// A template element's used style, derived as a plain element's is
    /// (`restyle_used.rs` `context`): no template tag is a field,
    /// surface or the root.
    fn template_used(
        &mut self,
        style: &Rc<Counted>,
        (parent, parent_used): &Parent,
        viewport: Viewport,
    ) -> Result<Rc<Used>, ElementError> {
        let kept = self.kept.as_ref().expect("restyle sets it");
        let blockifies = crate::restyle_used::blockifies;
        let context = Context {
            initial: &kept.initial,
            flex_item: parent_used
                .as_ref()
                .is_some_and(|p| blockifies(p.layout.display)),
            in_inline: parent_used.as_ref().is_some_and(|p| p.inline),
            to_viewport: false,
            scale: viewport.scale,
            text_like_field: false,
            number_field: false,
            surface: false,
            range: false,
        };
        // shared by the node path's table and key (`restyle_used.rs`
        // `find_used`): a template element's derivation reads nothing
        // else
        let key = UsedKey::new(style, parent_used.as_ref(), &context);
        if let Some(taken) = kept.shared.used.take(&key) {
            return Ok(taken);
        }
        let styles = ElementStyles {
            own: style,
            parent: parent.as_deref().map(|p| &**p),
        };
        let derived = used(styles, &context).map(Rc::new).map_err(|refusals| {
            ElementError::Refused(format!(
                "a node-free instance's element refuses its style: {refusals:?}; its node-by-node mount would show the refusal"
            ))
        })?;
        let kept = self.kept.as_mut().expect("restyle sets it");
        let pinned = (Rc::clone(style), parent_used.clone());
        kept.shared
            .used
            .insert(key, Rc::clone(&derived), pinned.0, pinned.1);
        Ok(derived)
    }
}

/// Whether a template element of `template` below its root, with the
/// attributes `elements` gives it, is a control or can take focus
/// (`focus.rs`): states then reach it that no other template element
/// takes. The root is a node, and takes its own.
fn holds_interactive(
    template: &vapors_dom::instance::Template,
    elements: &[Option<crate::dom_keyed::instance::view::ViewElement>],
) -> bool {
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
