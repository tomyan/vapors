//! The check that lets generated code take a direct path on
//! `vapors_elements::Document` (ported from A229, A225's Rule A
//! scaffolding). The compiler cannot see a Dom's calls: a third-party
//! `Dom` may read signals, register cleanups or create effects inside
//! them, which today belong to the caller's effect. So a direct path is
//! taken only when the mount's `D` is the library's own `Document`; any
//! other `D` runs the effect emitted exactly as before. A snippet body
//! (built against `dyn Dom`) and a crate below `vapors-elements`
//! (`DomPath::VaporsDom`, where `Document` cannot be named) emit the
//! effect alone, with no check.

/// The condition that picks the direct path: the mount's `D` is the
/// library's own `Document`. Never emitted below `vapors-elements`.
pub(super) const KNOWN_DOM: &str =
    "::std::any::TypeId::of::<D>() == ::std::any::TypeId::of::<vapors_elements::Document>()";
