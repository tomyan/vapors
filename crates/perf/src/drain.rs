//! A workload's drain after each frame (DEC-B-PERF): an `ElementsApp`
//! holds what a removal frees and what a disposal drops, and drops it
//! after the present, in `App::drawn`. The sampler never calls `drawn`
//! (`rows.rs`), so a workload that removes drops it here, untimed, all
//! of it: held work never piles up across samples, and its cost is
//! reported beside the judged frame rather than lost.

use std::cell::RefCell;
use std::time::Instant;

use vapors_elements::Document;

use crate::run::Drained;

/// Rounds a drain runs before it refuses: each round drops all that is
/// held, so a further round runs only when a dropped value held new
/// work (a value whose drop disposes an owner). No workload in this
/// crate needs a second round; 16 leaves room for nested values.
const MAX_ROUNDS: usize = 16;

/// Drops everything `document` and this thread's signals hold, round
/// after round until neither holds anything; `items` counts all it
/// dropped, the work later rounds found included.
///
/// # Panics
/// When work is still held after [`MAX_ROUNDS`] rounds: a drop chain that
/// never ends would hang the run.
pub(crate) fn drain_held(document: &RefCell<Document>) -> Drained {
    let started = Instant::now();
    let mut items = 0;
    // one look more than rounds: the last round may have emptied it
    for round in 0..=MAX_ROUNDS {
        let held = held_now(document);
        if held == 0 {
            return Drained {
                items,
                took: started.elapsed(),
            };
        }
        if round == MAX_ROUNDS {
            break;
        }
        items += held;
        let _ = vapors_signals::reclaim(usize::MAX);
        let _ = document.borrow_mut().reclaim(usize::MAX);
    }
    panic!(
        "a drain still held {} items after {MAX_ROUNDS} rounds: some dropped value holds new \
         work every time it drops; reproduce: cargo test -p vapors-perf --lib drain",
        held_now(document)
    );
}

fn held_now(document: &RefCell<Document>) -> usize {
    document.borrow().held_count() + vapors_signals::held_count()
}

/// The drains after `drained`'s frames as one line, reported and not
/// judged: items and wall time, median and largest.
pub(crate) fn drain_line(drained: &[Drained]) -> String {
    let items: Vec<usize> = drained.iter().map(|d| d.items).collect();
    let micros: Vec<u128> = drained.iter().map(|d| d.took.as_micros()).collect();
    let ([items_median, items_max], [micros_median, micros_max]) =
        (median_and_max(items), median_and_max(micros));
    format!(
        "drain after the frame (reported, not judged): {} frames, items median {items_median} \
         max {items_max}, µs median {micros_median} max {micros_max}",
        drained.len()
    )
}

/// The median (the upper one of an even count) and the largest; 0 for
/// none.
fn median_and_max<T: Ord + Copy + Default>(mut values: Vec<T>) -> [T; 2] {
    values.sort_unstable();
    let median = values.get(values.len() / 2).copied().unwrap_or_default();
    [median, values.last().copied().unwrap_or_default()]
}

#[cfg(test)]
#[path = "drain_tests.rs"]
mod tests;
