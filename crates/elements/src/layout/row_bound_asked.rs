//! The row bound and its shadow, asked of a document by the tests.

use vapors_dom::NodeId;
use vapors_text::TextBounder;

use super::{Bounder, Refused, RowBound};
use crate::document::Document;
use crate::layout::RowActual;

impl Document {
    /// The bound of `row`'s descendants from styles and text facts.
    pub(crate) fn row_bound(&self, row: NodeId) -> Result<RowBound, Refused> {
        let kept = self.kept.as_ref().expect("updated");
        let mut bounder = Bounder {
            arena: &self.arena,
            used: &kept.used,
            bundle: self.fonts.bundle(),
            scale: kept.viewport.scale,
            texts: &mut TextBounder::default(),
        };
        bounder.row(row)
    }

    /// What `row`'s descendants reach in the boxes as laid out
    /// (`layout/row_shadow.rs`).
    pub(crate) fn row_actual(&mut self, row: NodeId) -> Option<RowActual> {
        self.row_actuals(&[row]).pop().flatten()
    }

    /// As [`Document::row_actual`] for each of `rows`, the page's boxes
    /// placed once.
    pub(crate) fn row_actuals(&mut self, rows: &[NodeId]) -> Vec<Option<RowActual>> {
        self.boxes
            .row_actuals((&mut self.fonts, &mut self.texts), rows)
    }
}
