//! Keyed rows on `Document` whose text holes take each path (E544, A225
//! Rule B): a plain name of a sealed type is set once with no effect of
//! its own (its scope shares one, E554);
//! a reactive prop, an author `Display` that reads a signal and an
//! author type with a logged drop keep their effects, which run, drop
//! and are remade as before through removal, moves, reuse and
//! re-insertion. Holding and `{if}`: `text_rows.rs`.

use vapors_signals::batch;

use super::hole_mount::Mounted;
use super::hole_probe::{drops, owners, set_price, shown};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/compiler/src/codegen/text.rs and crates/dom/src/text_hole.rs; reproduce: cargo nextest run -p vapors-gui-bench-app hole_rows";

/// One row's texts: label, count, price, guard, live, label again.
fn row(index: usize, price: u32, live: u32) -> Vec<String> {
    let label = format!("row {index}");
    let (price, guard) = (format!("£{price}"), format!("guard {index}"));
    vec![
        label.clone(),
        "5".into(),
        price,
        guard,
        live.to_string(),
        label,
    ]
}

/// The child owners and nodes the one recorded row owner holds.
fn row_entries() -> usize {
    let owners = owners();
    assert_eq!(
        owners.len(),
        1,
        "one row mounted, so one owner recorded; {FIX}"
    );
    owners[0].held_entries()
}

#[test]
fn holes_of_sealed_names_share_one_effect_on_document() {
    // Given
    set_price(1);
    let control = Mounted::effects(vec![0]);
    let with_effects = row_entries();

    // When
    let page = Mounted::holes(vec![0]);
    let set_once = row_entries();

    // Then: three holes set once, each without an owner and a node
    assert_eq!(page.texts(), control.texts(), "{FIX}");
    assert_eq!(
        with_effects.checked_sub(set_once),
        Some(4),
        "`label` twice and `count` set once take 3 effects' owners and nodes away and the shared dom clone's one effect adds 2 back ({with_effects} against {set_once}); reproduce: cargo nextest run -p vapors-gui-bench-app holes_of_sealed_names"
    );
}

#[test]
fn a_reactive_prop_and_an_author_display_stay_live() {
    // Given
    set_price(1);
    let page = Mounted::holes(vec![0, 1]);

    // When
    page.live.set(7);
    set_price(9);

    // Then
    assert_eq!(page.texts(), vec![row(0, 9, 7), row(1, 9, 7)], "{FIX}");
    let _ = owners();
}

#[test]
fn moves_removal_and_reinsertion_keep_each_row_its_key() {
    // Given
    set_price(2);
    let page = Mounted::holes(vec![0, 1, 2]);

    // When
    page.keys.set(vec![2, 0, 1]);
    let moved = page.texts();
    page.keys.set(vec![2]);
    let removed = page.texts();
    page.keys.set(vec![0, 1, 2]);
    page.live.set(3);
    let restored = page.texts();

    // Then
    assert_eq!(
        moved,
        vec![row(2, 2, 0), row(0, 2, 0), row(1, 2, 0)],
        "{FIX}"
    );
    assert_eq!(removed, vec![row(2, 2, 0)], "{FIX}");
    assert_eq!(
        restored,
        vec![row(0, 2, 3), row(1, 2, 3), row(2, 2, 3)],
        "{FIX}"
    );
    let fresh = Mounted::holes(vec![0, 1, 2]);
    fresh.live.set(3);
    assert_eq!(
        restored,
        fresh.texts(),
        "re-inserted rows equal fresh ones; {FIX}"
    );
    let _ = owners();
}

#[test]
fn an_author_type_kept_by_its_effect_drops_when_its_row_is_removed() {
    // Given
    let control = Mounted::effects(vec![0, 1]);
    let control_at_mount = drops();
    control.keys.set(vec![0]);
    let control_at_removal = drops();

    // When
    let page = Mounted::holes(vec![0, 1]);
    let at_mount = drops();
    page.keys.set(vec![0]);
    let at_removal = drops();

    // Then
    assert_eq!(
        (at_mount, at_removal),
        (control_at_mount, control_at_removal),
        "an author type drops when it does with every hole an effect; reproduce: cargo nextest run -p vapors-gui-bench-app an_author_type_kept"
    );
    let _ = owners();
}

#[test]
fn rows_mounted_inside_a_batch_show_their_text_before_it_ends() {
    // Given
    set_price(4);

    // When
    let (texts, page) = batch(|| {
        let page = Mounted::holes(vec![0]);
        (page.texts(), page)
    });

    // Then
    assert_eq!(texts, vec![row(0, 4, 0)], "{FIX}");
    assert_eq!(page.texts(), vec![row(0, 4, 0)], "{FIX}");
    let _ = owners();
}

#[test]
fn effects_reading_one_signal_run_in_the_same_order_as_with_every_hole_an_effect() {
    // Given
    let control = Mounted::effects(vec![1, 2, 3]);
    let _ = shown();
    set_price(5);
    let with_effects = shown();
    control.keys.set(Vec::new());

    // When
    let page = Mounted::holes(vec![1, 2, 3]);
    let _ = shown();
    set_price(6);
    let set_once = shown();

    // Then (A235 R7(b): readers of one signal run in creation order)
    assert_eq!(with_effects.len(), 3, "{with_effects:?}; {FIX}");
    assert_eq!(
        set_once, with_effects,
        "reproduce: cargo nextest run -p vapors-gui-bench-app effects_reading_one_signal"
    );
    assert_eq!(page.texts().len(), 3, "{FIX}");
    let _ = owners();
}
