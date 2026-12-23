//! Which text holes generated code may set once, at mount, with no
//! effect (E544, A225 Rule B). Not for use outside generated code.
//!
//! A hole `{name}` keeps its effect unless `name`'s type, as rustc sees
//! it at the hole, is one of the sealed types below. Their `Display`
//! impls are std's: they read no signal and run no user code, and the
//! values have no `Drop` anyone can observe. So the effect's first run
//! is its only run, and dropping the captured copy at mount rather than
//! at disposal changes nothing but the signal graph's own counts.
//!
//! The choice is made by method resolution (autoref specialisation):
//! generated code writes `let hole = &Hole(&name); hole.text_is_sealed()`.
//! rustc first looks for the method on `Hole<T>` itself, found only for
//! a sealed `T` ([`Sealed`], `true`), then on `&Hole<T>`, which every
//! `T` has ([`ViaEffect`], `false`). A generic `T`, an author type, a
//! reference to a sealed type (`&str` aside, which is listed) and every
//! type not listed take the effect.

/// A borrowed hole value, asked whether its type is sealed.
pub struct Hole<'a, T: ?Sized>(pub &'a T);

/// The answer for a type listed below: set once, no effect.
pub trait Sealed {
    /// `true`: this hole's text cannot change after mount.
    #[must_use]
    fn text_is_sealed(&self) -> bool {
        true
    }
}

/// The answer for every other type: keep the effect.
pub trait ViaEffect {
    /// `false`: this hole keeps its effect.
    #[must_use]
    fn text_is_sealed(&self) -> bool {
        false
    }
}

impl<T: ?Sized> ViaEffect for &Hole<'_, T> {}

impl Sealed for Hole<'_, String> {}
impl Sealed for Hole<'_, &str> {}
impl Sealed for Hole<'_, bool> {}
impl Sealed for Hole<'_, char> {}
impl Sealed for Hole<'_, f32> {}
impl Sealed for Hole<'_, f64> {}
impl Sealed for Hole<'_, i8> {}
impl Sealed for Hole<'_, i16> {}
impl Sealed for Hole<'_, i32> {}
impl Sealed for Hole<'_, i64> {}
impl Sealed for Hole<'_, i128> {}
impl Sealed for Hole<'_, isize> {}
impl Sealed for Hole<'_, u8> {}
impl Sealed for Hole<'_, u16> {}
impl Sealed for Hole<'_, u32> {}
impl Sealed for Hole<'_, u64> {}
impl Sealed for Hole<'_, u128> {}
impl Sealed for Hole<'_, usize> {}

#[cfg(test)]
#[path = "text_hole_tests.rs"]
mod tests;
