//! A node-free instance's template elements styled (E712): after its
//! root, each template element in creation order, by the compiled
//! winners and the share table as a node of that key is
//! (`restyle_share.rs`), the first of each key and state held against
//! the full cascade as `restyle_compiled.rs` holds a node's; then its
//! used style, derived as a node's is. The cascade reads each one
//! through its template view (`instance_view.rs`).

use std::rc::Rc;

use vapors_dom::instance::{TemplateElement, TemplateKind};
use vapors_dom::{NodeId, StyleKey};

use crate::Viewport;
use crate::document::Document;
use crate::dom_keyed::instance::row::Row;
use crate::dom_keyed::instance::view::{StyleView, TemplateRef};
use crate::dom_keyed::instance::{Instance, InstanceStyles};
use crate::error::ElementError;
use crate::style::{Counted, ShareKeyRef, Used};
use crate::update::environment;

/// A template element's parent styles: computed and used.
pub(crate) type Parent = (Option<Rc<Counted>>, Option<Rc<Used>>);

/// A template element's styles, or why its row cannot stay compact: an
/// instance risk (E8) or a used-style refusal from the verdict. The row is then
/// made ordinary, where the node-by-node checks report the refusal.
pub(crate) enum MemberStyle {
    Styled(Rc<Counted>, Rc<Used>),
    NotCompact(String),
}

/// A compact row's template element styles, or why it cannot stay
/// compact ([`MemberStyle`]).
pub(crate) enum TemplateStyles {
    Styled(InstanceStyles),
    NotCompact(String),
}

/// What `restyle_instance` found: styles kept, and whether the caller
/// marks the root; or a row to make ordinary.
pub(crate) enum InstanceVerdict {
    Styled { mark: bool },
    NotCompact,
}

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
    /// Styles equal in full keep the instance's shared styles, so a
    /// deferred row's record still holds them (`row_record_members.rs`
    /// `mismatch` compares by pointer); other styles replace them. Whether
    /// the caller marks the root: when a used style changed, or a computed
    /// one alone did and the root is a deferred row or under one, so the
    /// row is decided again.
    ///
    /// A row that cannot stay compact keeps its styles, and is
    /// [`InstanceVerdict::NotCompact`]; in the proof mode, which has no
    /// fallback, it is refused as before.
    ///
    /// # Errors
    /// A refusal its node-by-node mount would meet, or a CSS error.
    pub(crate) fn restyle_instance(
        &mut self,
        root: NodeId,
        viewport: Viewport,
    ) -> Result<InstanceVerdict, ElementError> {
        let element = self.element_mut(root, "restyle_instance");
        let mut instance = element
            .instance
            .take()
            .expect("a node-free root holds its instance");
        let styled = match self.style_template(root, &instance, viewport) {
            Ok(TemplateStyles::NotCompact(why)) => {
                self.put_back(root, instance);
                return self.not_compact(why);
            }
            Ok(TemplateStyles::Styled(styles)) => Ok(styles),
            Err(error) => Err(error),
        };
        let held = styled
            .as_ref()
            .map_or_else(|_| InstanceStyles::default(), Clone::clone);
        let current =
            (instance.styles()).expect("restyle_instance: a node-free root holds node-free values");
        let moved = !current.same_as(&held);
        let changed = moved || !current.same_in_full(&held);
        // recorded on the write itself, refused restyle included (its
        // styles are emptied and it returns with no mark below)
        if changed {
            instance.replace_styles(root, held, &mut self.instances.writes);
        }
        self.put_back(root, instance);
        // a change to computed styles alone moves no box: only a deferred
        // row's record, which holds the styles it was decided with, needs
        // the mark (`layout/row_defer_written.rs`)
        let mark = styled.map(|_| moved || (changed && self.in_deferred_row(root)))?;
        #[cfg(test)]
        let mark = mark && !self.instances.unmarked_restyles;
        Ok(InstanceVerdict::Styled { mark })
    }

    /// Puts back the instance [`Self::restyle_instance`] took from
    /// `root`, whose slot is empty meanwhile.
    fn put_back(&mut self, root: NodeId, instance: Box<Instance>) {
        let element = self.element_mut(root, "restyle_instance");
        debug_assert!(
            element.instance.is_none(),
            "restyle: {root:?} took an instance meanwhile"
        );
        element.instance = Some(instance);
    }

    /// A row that cannot stay compact: made ordinary after the restyle,
    /// or in the proof mode refused as before.
    fn not_compact(&self, why: String) -> Result<InstanceVerdict, ElementError> {
        if self.proof_mode() {
            return Err(ElementError::Refused(why));
        }
        Ok(InstanceVerdict::NotCompact)
    }

    /// Styles the template elements of the node-free instance rooted at
    /// `root` in creation order, each one by one, or, where `share` holds
    /// whether its template's interactive, from the kept styles of an
    /// element of equal inputs when there is one
    /// (`instance_restyle_share.rs`).
    pub(crate) fn style_elements(
        &mut self,
        root: NodeId,
        instance: &Instance,
        viewport: Viewport,
        share: Option<bool>,
    ) -> Result<TemplateStyles, ElementError> {
        let kept = self.kept.as_ref().expect("restyle sets it");
        let root_parent: Parent = (kept.styles.rc(root).cloned(), kept.used.get(&root).cloned());
        let mut styles = InstanceStyles::sized(instance.template().nodes.len());
        let mut row = Row::new(root, instance, share);
        for (index, node) in instance.template().nodes.iter().enumerate().skip(1) {
            let TemplateKind::Element(element) = &node.kind else {
                continue;
            };
            let parent = match usize::from(node.parent.expect("a template node under the root")) {
                0 => root_parent.clone(),
                parent => styles.parent(parent),
            };
            let at = (
                u16::try_from(index).expect("a template's nodes fit u16"),
                element,
            );
            let member = match share {
                Some(_) => self.shared_member(&mut row, at, &parent, viewport)?,
                None => self.style_member(&mut row, at, &parent, viewport)?,
            };
            match member {
                MemberStyle::Styled(style, used) => styles.set(index, style, used),
                MemberStyle::NotCompact(why) => return Ok(TemplateStyles::NotCompact(why)),
            }
        }
        Ok(TemplateStyles::Styled(styles))
    }

    /// Template element `index` of `row` styled by the plan of its key,
    /// as a node of that key is, refused where a node would be.
    pub(crate) fn style_member(
        &mut self,
        row: &mut Row<'_>,
        (index, element): (u16, &'static TemplateElement),
        parent: &Parent,
        viewport: Viewport,
    ) -> Result<MemberStyle, ElementError> {
        row.compose(&mut self.keyed_texts)?;
        let (elements, interactive) = row.views();
        let plan = self.plan_key(element.key)?;
        let view = TemplateRef {
            arena: &self.arena,
            root: row.root,
            template: row.instance.template(),
            record: row.instance.record(),
            elements,
            index,
        };
        let probed = StyleView::Template(view);
        if let Some(why) = (self.sheets.instance_risks).refusal(&probed, element.key, interactive) {
            return Ok(MemberStyle::NotCompact(why));
        }
        let found = self.view_style(view, &plan, parent.0.as_ref(), viewport)?;
        let style = self.keep_view_style(element.key, found, parent.0.clone())?;
        Ok(match self.template_used(&style, parent, viewport) {
            Ok(derived) => MemberStyle::Styled(style, derived),
            Err(why) => MemberStyle::NotCompact(why),
        })
    }

    /// What `key` asks of its elements' styling: its compiled rules, and
    /// whether its elements share, decided once per `Kept` as a node's
    /// key is.
    fn plan_key(&mut self, key: &'static StyleKey) -> Result<Plan, ElementError> {
        let Some(winners) = key.winners.compiled() else {
            return Ok(Plan::Full);
        };
        let shares = self.compact_shareable(key)?;
        let (rules, _) = self.compiled_key(key, winners)?;
        Ok(Plan::Compiled { rules, shares })
    }

    /// Whether every element of `key` takes the share table's style
    /// (`instance_restyle_share.rs`).
    pub(crate) fn member_shares(&mut self, key: &'static StyleKey) -> Result<bool, ElementError> {
        Ok(matches!(
            self.plan_key(key)?,
            Plan::Compiled { shares: true, .. }
        ))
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
        if let Some(style) = share_key.as_ref().and_then(|k| kept.shared.take_compact(k)) {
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
}
