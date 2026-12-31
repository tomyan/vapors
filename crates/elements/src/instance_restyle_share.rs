//! A node-free instance's template elements, each taken from the kept
//! styles of an element of equal inputs where its template allows
//! (`style/template_share.rs`), else styled one by one and kept. A
//! template allows it when its root's key and every element's key take
//! the share table's style, and no instance risk can reach an element of
//! theirs in the states its instances' elements could take: each
//! element's styles are then a function of the inputs the table
//! compares, and no refusal depends on the element. Debug builds style
//! every element that takes kept styles one by one as well and panic on
//! a difference or a refusal of that element, naming the template and
//! the element, unless a test switched to the release path.

use std::rc::Rc;

use vapors_dom::NodeId;
use vapors_dom::instance::{TemplateElement, TemplateKind};

use crate::Viewport;
use crate::document::Document;
use crate::dom_keyed::instance::Instance;
use crate::dom_keyed::instance::restyle::{MemberStyle, Parent, TemplateStyles};
use crate::dom_keyed::instance::row::Row;
use crate::error::ElementError;
use crate::style::{Counted, Decided, ElementInputs, Used};

impl Document {
    /// The styles of the template elements of the node-free instance
    /// rooted at `root`, whose own styles are kept.
    pub(crate) fn style_template(
        &mut self,
        root: NodeId,
        instance: &Instance,
        viewport: Viewport,
    ) -> Result<TemplateStyles, ElementError> {
        let share = self.template_shares(root, instance)?;
        let styles = self.style_elements(root, instance, viewport, share)?;
        #[cfg(feature = "e712-diag")]
        if share.is_none() {
            let elements = instance.template().nodes.iter().skip(1);
            let count = elements
                .filter(|n| matches!(n.kind, TemplateKind::Element(_)))
                .count();
            crate::dom_keyed::instance::ELEMENTS_STYLED.with(|n| n.set(n.get() + count));
        }
        Ok(styles)
    }

    /// Template element `index` of `row`: the kept styles of an element
    /// of equal inputs, or styled one by one and kept.
    pub(crate) fn shared_member(
        &mut self,
        row: &mut Row<'_>,
        (index, element): (u16, &'static TemplateElement),
        parent: &Parent,
        viewport: Viewport,
    ) -> Result<MemberStyle, ElementError> {
        let inputs = ElementInputs {
            template: row.instance.template(),
            index,
            element,
            parent: (parent.0.as_ref(), parent.1.as_ref()),
            scale: viewport.scale,
            record: row.instance.record(),
        };
        let kept = self.kept.as_ref().expect("restyle sets it");
        if let Some(taken) = kept.shared.templates.get(&inputs) {
            // off in a release build, where it compiles out, and in a
            // debug build whose test switched to the release path
            // (`verify_as_release`)
            if cfg!(debug_assertions) && self.compare_every_element {
                self.check_member(row, (index, element), parent, viewport, &taken)?;
            }
            #[cfg(feature = "e712-diag")]
            crate::dom_keyed::instance::ELEMENTS_SHARED.with(|n| n.set(n.get() + 1));
            return Ok(MemberStyle::Styled(taken.0, taken.1));
        }
        #[cfg(feature = "e712-diag")]
        crate::dom_keyed::instance::ELEMENTS_STYLED.with(|n| n.set(n.get() + 1));
        let member = self.style_member(row, (index, element), parent, viewport)?;
        // a row that cannot stay compact leaves no entry another row takes
        if let MemberStyle::Styled(style, used) = &member {
            let kept = self.kept.as_mut().expect("restyle sets it");
            kept.shared.templates.insert(&inputs, style, used);
        }
        Ok(member)
    }

    /// Panics when `taken` is not what styling the element one by one
    /// gives, or when that styling refuses: a hit takes no refusal, so
    /// a refusal here is one a release build would skip. A refusal of the
    /// row's attributes is passed on: it is another element's, which a
    /// release build meets at that element, as it takes no kept styles.
    fn check_member(
        &mut self,
        row: &mut Row<'_>,
        at: (u16, &'static TemplateElement),
        parent: &Parent,
        viewport: Viewport,
        taken: &(Rc<Counted>, Rc<Used>),
    ) -> Result<(), ElementError> {
        row.compose(&mut self.keyed_texts)?;
        let site = row.instance.template().site;
        let refused = |error: &dyn std::fmt::Display| -> ! {
            panic!(
                "element {} of {site} took kept styles, yet styled one by one it is refused: {error} (instance_restyle_share.rs); reproduce: cargo nextest run -p vapors-gui-bench-app --features e712-diag template_share",
                at.0
            )
        };
        let member = self
            .style_member(row, at, parent, viewport)
            .unwrap_or_else(|error| refused(&error));
        let (style, used) = match member {
            MemberStyle::Styled(style, used) => (style, used),
            MemberStyle::NotCompact(why) => refused(&why),
        };
        assert!(
            **style == **taken.0 && used == taken.1,
            "the kept styles of element {} of {} differ from its own (instance_restyle_share.rs); reproduce: cargo nextest run -p vapors-gui-bench-app --features e712-diag template_share",
            at.0,
            row.instance.template().site
        );
        Ok(())
    }

    /// Whether the instances of `instance`'s template may take kept
    /// styles, and if so whether they are interactive: decided once per
    /// `Kept`; never for a root not of the template's root key.
    fn template_shares(
        &mut self,
        root: NodeId,
        instance: &Instance,
    ) -> Result<Option<bool>, ElementError> {
        let template = instance.template();
        let key = self
            .arena
            .get(root, "template_shares")
            .element()
            .and_then(|e| e.key);
        if !key.is_some_and(|key| std::ptr::eq(key, template.root().key)) {
            return Ok(None);
        }
        let address = std::ptr::from_ref(template) as usize;
        let kept = self.kept.as_ref().expect("restyle sets it");
        if let Some(decided) = kept.shared.templates.decision(address) {
            return Ok(decided.sharing());
        }
        let decided = self.decide_template(root, instance)?;
        let kept = self.kept.as_mut().expect("restyle sets it");
        kept.shared.templates.decide(address, decided);
        Ok(decided.sharing())
    }

    fn decide_template(
        &mut self,
        root: NodeId,
        instance: &Instance,
    ) -> Result<Decided, ElementError> {
        let template = instance.template();
        if !self.compact_shareable(template.root().key)? {
            return Ok(Decided::Alone);
        }
        let mut row = Row::new(root, instance, None);
        row.compose(&mut self.keyed_texts)?;
        let interactive = row.views().1;
        for node in &template.nodes[1..] {
            let TemplateKind::Element(element) = &node.kind else {
                continue;
            };
            if !self.member_shares(element.key)?
                || !self
                    .sheets
                    .instance_risks
                    .never_reach(element.key, interactive)
            {
                return Ok(Decided::Alone);
            }
        }
        Ok(Decided::Shares { interactive })
    }
}
