//! CSS grid behind vapors-elements' `grid` feature (on by default): a
//! build that leaves it out (touché's page, for its size,
//! docs/design/text-stack-size.md) refuses `display: grid` and the grid
//! properties, naming the feature, rather than lay grid out as anything
//! else.
//!
//! Both builds are checked: `cargo xtask ci` lints the library without
//! the feature and runs the crate's tests without it, `tests/grid_off.rs`
//! among them. Tests whose pages use grid are gated on the feature.

use taffy::Display;

/// Why a property or display that needs grid is refused without it.
pub(crate) const GRID_OFF: &str = "needs CSS grid, which this build leaves out (vapors-elements' `grid` feature); turn the feature on, or lay it out with flex";

/// Why `justify-items` and `justify-self` are refused without it: flex
/// ignores them, so in this build they apply to nothing.
pub(crate) const JUSTIFY_OFF: &str = "is grid-only in this build, which leaves CSS grid out (vapors-elements' `grid` feature), and flex ignores it; remove it, or turn the feature on";

/// `display: grid` (or a blockified `inline-grid`, as `written`): a grid
/// container, or, without the feature, refused naming what was written.
// with the feature it is always Ok; the Result is the build without it
#[cfg_attr(feature = "grid", allow(clippy::unnecessary_wraps))]
pub(crate) fn grid(written: &str) -> Result<Display, String> {
    #[cfg(feature = "grid")]
    {
        let _ = written;
        Ok(Display::Grid)
    }
    #[cfg(not(feature = "grid"))]
    Err(format!("`display: {written}` {GRID_OFF}"))
}

/// Whether a box of `display` makes its children flex or grid items.
pub(crate) fn is_container(display: Display) -> bool {
    is_grid(display) || display == Display::Flex
}

/// Whether a box of `display` is a grid container: never in a build
/// without the feature, which refuses `display: grid` (`grid`).
pub(crate) fn is_grid(display: Display) -> bool {
    #[cfg(feature = "grid")]
    {
        display == Display::Grid
    }
    #[cfg(not(feature = "grid"))]
    {
        let _ = display;
        false
    }
}
