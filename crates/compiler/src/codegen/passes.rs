//! A component's emissions: the node names are counted, made at their
//! width, then emitted again knowing them, so `detached_root` judges
//! by the names the emitted code binds (see `generate`).

use std::collections::HashSet;

use super::emit::Emitter;
use super::{PropsIndex, emit_template, key_winners, script};
use crate::CompileError;
use crate::ast::Component;
use crate::source::Source;

/// The emissions of one component (see `generate`).
pub(super) struct Passes<'a> {
    pub component: &'a Component,
    pub source: &'a Source,
    pub info: &'a script::ScriptInfo,
    pub index: Option<&'a PropsIndex>,
    pub dom: crate::build::DomPath,
    pub winners: &'a key_winners::Winners<'a>,
}

impl<'a> Passes<'a> {
    /// Emits knowing the names (`names`), so `detached_root` judges by
    /// the names this code binds; this pass must make the same names.
    pub fn emit(&self) -> Result<Emitter<'a>, Vec<CompileError>> {
        let (width, names) = self.names()?;
        let emitter = self.pass(width, Some(names.clone()))?;
        assert_eq!(
            emitter.generated(),
            &names,
            "{}: the emission knowing its names made others; the detached-root rule would \
             judge by the wrong ones. Fix the emitter so a name does not depend on \
             `known_names` (cargo run -p vapors-compiler --bin wisp-check -- {})",
            self.component.site_name(),
            self.component.path
        );
        Ok(emitter)
    }

    /// The counter width and the names the generated code binds: counted
    /// at width 1, then made at their width when it is over 1.
    fn names(&self) -> Result<(usize, HashSet<String>), Vec<CompileError>> {
        let counted = self.pass(1, None)?;
        let width = digits(counted.names_made().saturating_sub(1));
        let at_width = if width > 1 {
            self.pass(width, None)?
        } else {
            counted
        };
        Ok((width, at_width.generated().clone()))
    }

    fn pass(
        &self,
        width: usize,
        known: Option<HashSet<String>>,
    ) -> Result<Emitter<'a>, Vec<CompileError>> {
        let place = (width, self.index, self.dom);
        emit_template(
            self.component,
            self.source,
            self.info,
            place,
            (Some(self.winners), known),
        )
    }
}

/// Decimal digits in `n`: 1 for 0 to 9.
fn digits(n: usize) -> usize {
    n.checked_ilog10().map_or(1, |log| log as usize + 1)
}
