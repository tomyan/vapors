//! A mount whose only bindings are set-once holes flushes effects left
//! scheduled as a hole's effect does (E544, as A229 found for `style:`).
//! An effect that panics inside a flush leaves the effects after it
//! scheduled; the next top-level `Effect::new` runs them, because its
//! first run is inside `batch`. The set-once path runs inside `batch`
//! too, so it flushes at the same place, and not inside an outer batch.

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use vapors_elements::Document;
use vapors_signals::{Effect, Owner, Signal, batch};

use super::hole_mount::document;
use super::hole_pages::text_row::{TextRow, TextRowProps};
use super::hole_probe::owners;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "the set-once path's batch is emitted by emit_batched in crates/compiler/src/codegen/text.rs; reproduce: cargo nextest run -p vapors-gui-bench-app text_flush";

/// An owner holding a panicking effect and a counting one after it,
/// with the counting one left scheduled by a caught panic, and its run
/// count (1 after creation).
fn scheduled_after_a_caught_panic() -> (Owner, Rc<Cell<usize>>) {
    let (owner, source, runs) = (Owner::new(), Signal::new(0), Rc::new(Cell::new(0)));
    let counted = Rc::clone(&runs);
    owner.with(|| {
        Effect::new(move || assert_ne!(source.get(), 1, "deliberate panic (E544 test)"));
        Effect::new(move || {
            let _tracked = source.get();
            counted.set(counted.get() + 1);
        });
    });
    let caught = catch_unwind(AssertUnwindSafe(|| source.set(1)));
    assert!(
        caught.is_err(),
        "the first effect panics in the flush; {FIX}"
    );
    assert_eq!(
        runs.get(),
        1,
        "the counting effect is left scheduled; {FIX}"
    );
    (owner, runs)
}

fn mount_text_row(dom: &Rc<RefCell<Document>>) -> TextRow {
    let body = dom.borrow().body();
    TextRow::mount(dom, body, TextRowProps { index: 0 })
}

/// The counting effect's runs after a top-level mount of the row,
/// mounted as an instance (E712) or node by node.
fn runs_after_a_top_level_mount(instances: bool) -> usize {
    // Given
    let (dom, _body) = document();
    dom.borrow_mut().set_instances(instances);
    let (owner, runs) = scheduled_after_a_caught_panic();

    // When
    let _row = mount_text_row(&dom);

    let ran = runs.get();
    owner.dispose();
    let _ = owners();
    ran
}

#[test]
fn a_top_level_text_row_mount_runs_effects_a_caught_panic_left_scheduled() {
    assert_eq!(
        runs_after_a_top_level_mount(false),
        2,
        "the mount's holes flushed the scheduled effect; {FIX}"
    );
}

#[test]
fn a_top_level_text_row_instance_mount_runs_effects_a_caught_panic_left_scheduled() {
    assert_eq!(
        runs_after_a_top_level_mount(true),
        2,
        "the instance's mount flushed the scheduled effect, as the hand-over runs in batch (crates/compiler/src/codegen/instance_emit.rs); {FIX}"
    );
}

#[test]
fn a_text_row_mounted_inside_a_batch_leaves_scheduled_effects_to_its_end() {
    // Given
    let (dom, _body) = document();
    let (owner, runs) = scheduled_after_a_caught_panic();

    // When
    let (_row, inside) = batch(|| (mount_text_row(&dom), runs.get()));

    // Then
    assert_eq!(inside, 1, "no flush inside the batch; {FIX}");
    assert_eq!(runs.get(), 2, "the batch's end flushed it; {FIX}");
    owner.dispose();
    let _ = owners();
}
