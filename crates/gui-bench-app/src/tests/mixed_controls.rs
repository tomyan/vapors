//! The signals the mixed-row test pages' dynamic children read
//! (`tests/pages/mixed_*.wisp`): one set for every row of a page.

use vapors_signals::Signal;

/// Whether the button's block shows, its label, the presses it
/// counted and the checkbox's state.
#[derive(Clone, Copy)]
pub(crate) struct MixedControls {
    pub shown: Signal<bool>,
    pub label: Signal<String>,
    pub presses: Signal<u32>,
    pub ticked: Signal<bool>,
}

impl MixedControls {
    /// The button shown, labelled "go", unpressed; the checkbox clear.
    pub(crate) fn new() -> Self {
        Self {
            shown: Signal::new(true),
            label: Signal::new("go".to_owned()),
            presses: Signal::new(0),
            ticked: Signal::new(false),
        }
    }
}
