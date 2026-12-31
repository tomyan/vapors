//! A compact row's template element's used style, derived as a plain
//! element's is and shared through the node path's table.

use std::rc::Rc;

use crate::Viewport;
use crate::document::Document;
use crate::dom_keyed::instance::restyle::{MemberStyle, Parent};
use crate::style::{Context, Counted, ElementStyles, Used, UsedKey, used};

impl Document {
    /// A template element's used style with its computed `style`, or why
    /// its row cannot stay compact.
    ///
    /// A computed style holding a `calc()` holds one with a % term (the
    /// cascade evaluates every other calc to px), which layout resolves
    /// through the kept calcs by its address; only nodes register there
    /// (`style_checks.rs` `recheck_styled`), so the row is made ordinary
    /// and lays out as with selection off. Keeping such rows compact
    /// would need their members' calcs registered under the instance,
    /// with a count of owners for a style rows share.
    pub(crate) fn member_used(
        &mut self,
        style: Rc<Counted>,
        parent: &Parent,
        viewport: Viewport,
    ) -> MemberStyle {
        if style.holds_calc() {
            let why = "a member's style holds a calc() with a % term, which layout reads from the kept calcs only nodes register";
            return MemberStyle::NotCompact(why.to_owned());
        }
        match self.template_used(&style, parent, viewport) {
            Ok(derived) => MemberStyle::Styled(style, derived),
            Err(why) => MemberStyle::NotCompact(why),
        }
    }

    /// A template element's used style, derived as a plain element's is
    /// (`restyle_used.rs` `context`): no template tag is a field,
    /// surface or the root.
    pub(crate) fn template_used(
        &mut self,
        style: &Rc<Counted>,
        (parent, parent_used): &Parent,
        viewport: Viewport,
    ) -> Result<Rc<Used>, String> {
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
            format!(
                "a node-free instance's element refuses its style: {refusals:?}; its node-by-node mount would show the refusal"
            )
        })?;
        let kept = self.kept.as_mut().expect("restyle sets it");
        let pinned = (Rc::clone(style), parent_used.clone());
        kept.shared
            .used
            .insert(key, Rc::clone(&derived), pinned.0, pinned.1);
        Ok(derived)
    }
}
