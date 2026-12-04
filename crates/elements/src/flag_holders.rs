//! How many elements the pointer's and focus's flag changes visited,
//! for the tests that bound that work (docs/plans/flag-holders.md).

/// The work flag changes did.
#[derive(Default)]
pub(crate) struct FlagHolders {
    /// The elements flag changes read or wrote, which the tests take.
    visits: usize,
}

impl FlagHolders {
    /// A flag change read or wrote one element.
    pub(crate) fn visited(&mut self) {
        self.visits += 1;
    }
}

#[cfg(test)]
#[path = "flag_holders_tests.rs"]
mod tests;
