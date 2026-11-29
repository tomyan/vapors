//! `font-family: monospace` (or `ui-monospace`) in a document whose font
//! system binds no monospace face (`FontBundle::with_monospace`; Tom,
//! entry 180: an app that draws no monospace need not bundle one) is
//! refused, naming the element that declares it and where, rather than
//! drawn in a fallback face. An element inheriting it is reported by the
//! ancestor that declared it.

use vapors_css::property::longhands::FONT_FAMILY;
use vapors_dom::NodeId;

use crate::document::Document;
use crate::error::ElementError;
use crate::style::{Face, UsedMap};

const REASON: &str = "is a generic family this document's font system does not bind: its FontBundle gives no monospace face; give one with FontBundle::with_monospace, or use sans-serif";

impl Document {
    /// The refusal for `node` when its text is in a `monospace` the font
    /// system's bundle does not bind.
    pub(crate) fn unbound_monospace(&self, node: NodeId, used: &UsedMap) -> Option<ElementError> {
        if self.fonts.bundle().has_monospace() || used.get(&node)?.text.face != Face::Monospace {
            return None;
        }
        let styles = &self.kept.as_ref()?.styles;
        let parent = self.chain(node).get(1).and_then(|&p| styles.get(p));
        let own = crate::style::ElementStyles {
            own: styles.get(node)?,
            parent,
        };
        let refusal = own.refusal(FONT_FAMILY, REASON.to_owned())?;
        self.unhonoured(node, vec![refusal]).next()
    }
}
