//! The Dom type a builder closure takes (`Emitter::dom_type`).

use std::fmt;

/// The component's generic `D`, or `dyn Dom` inside a snippet body
/// (`vapors_dom::Snippet` says why).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DomType {
    /// The mount's `D`.
    Generic,
    /// `dyn Dom`, in a snippet body.
    Dyn,
}

impl fmt::Display for DomType {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Generic => "D",
            Self::Dyn => "dyn Dom",
        })
    }
}
