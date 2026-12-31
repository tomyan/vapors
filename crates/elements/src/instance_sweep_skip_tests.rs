//! A quiet update's sweep runs the template table's sweep only when its
//! used or computed table dropped an entry in the same sweep: those
//! tables hold every style a template entry names, so nothing else can
//! leave one dead (`style/share.rs`). An update with work always runs it.

use vapors_dom::Dom;
use vapors_dom::instance::RecordBuilder;

use super::super::shared_page::{Member, nested, rows, template};
use super::super::test_page::viewport;
use super::{FIX, kept_templates, page, quiet_update, sweeps};
use crate::document::Document;
use crate::style::{Decided, Shared};

fn shared(doc: &Document) -> &Shared {
    &doc.kept.as_ref().expect("styled").shared
}

fn template_sweeps(doc: &Document) -> usize {
    shared(doc).template_sweeps
}

#[test]
fn a_quiet_update_whose_other_tables_drop_nothing_skips_the_template_sweep() {
    // Given: compact rows, updated
    let (mut doc, _roots) = page();
    doc.update(viewport()).expect("updates");
    let kept = kept_templates(&doc);
    let before = (sweeps(&doc), template_sweeps(&doc));

    // When: the first quiet update, which owes a sweep
    quiet_update(&mut doc);

    // Then: it swept, and the template table was kept unswept
    let after = (sweeps(&doc), template_sweeps(&doc));
    assert_eq!(after, (before.0 + 1, before.1), "{FIX}");
    assert_eq!(kept_templates(&doc), kept, "{FIX}");
}

#[test]
fn an_update_with_work_sweeps_the_template_table_though_nothing_dropped() {
    // Given: compact rows and an ordinary leaf beside them, updated, then
    // a quiet update
    let (mut doc, _roots) = page();
    let leaf = doc.create_element("div");
    let body = doc.body();
    doc.append(body, leaf);
    doc.update(viewport()).expect("updates");
    quiet_update(&mut doc);
    let before = template_sweeps(&doc);

    // When: an update with work restyling the leaf alone, which no
    // shared style descends from, so no table drops an entry
    doc.set_attribute(leaf, "data-z", "1");
    doc.update(viewport()).expect("updates");

    // Then
    assert_eq!(template_sweeps(&doc), before + 1, "{FIX}");
}

#[test]
fn a_nested_members_template_styles_go_in_the_quiet_update_that_drops_its_parents_used_style() {
    // Given: rows of a member inside a member, updated, then removed
    // with nothing held and updated again
    let css = ".a { height: 10px; } .cell { width: 10px; height: 10px; }";
    let records = [(); 3].map(|()| RecordBuilder::new(0, 0).finish());
    let (mut doc, roots) = rows(nested(css, ["a", "cell"]), (css, ""), &records);
    doc.update(viewport()).expect("updates");
    let parents = shared(&doc).templates.used_of(1);
    assert!(!parents.is_empty(), "the outer member's styles are kept");
    for root in roots {
        doc.remove(root);
    }
    doc.update(viewport()).expect("updates");
    assert!(kept_templates(&doc) > 0, "the update with work kept them");

    // When, Then: in each quiet update, the template table is empty
    // exactly when the outer member's used style has gone. The inner
    // entry pins it, so it goes in that pass or a later one. This alone
    // cannot tell a drop in this call from one left over from the call
    // before; the debug assertion a skipped sweep makes catches that
    // (`a_dead_template_entry_the_skipped_sweep_would_keep_fails_the_debug_check`)
    for _ in 0..4 {
        quiet_update(&mut doc);
        let gone = parents.iter().all(|used| used.strong_count() == 0);
        assert_eq!(kept_templates(&doc) == 0, gone, "{FIX}");
    }
    assert_eq!(kept_templates(&doc), 0, "{FIX}");
}

#[test]
fn a_template_decided_alone_keeps_no_template_styles() {
    // Given: a rule of a sheet the keys' winners do not name, reading a
    // sibling, so the cell's key does not share
    let css = ".a { height: 10px; } .cell { width: 10px; }";
    let global = ".a + .cell { height: 12px; }";
    let member = |class| Member {
        class,
        toggle: None,
        width: false,
    };
    let alone = template(css, &[member("a"), member("cell")]);
    let records = [(); 3].map(|()| RecordBuilder::new(0, 0).finish());
    let (mut doc, _roots) = rows(alone, (css, global), &records);

    // When
    doc.update(viewport()).expect("updates");
    quiet_update(&mut doc);

    // Then
    let address = std::ptr::from_ref(alone) as usize;
    let decided = shared(&doc).templates.decision(address);
    assert_eq!(
        (decided, kept_templates(&doc)),
        (Some(Decided::Alone), 0),
        "{FIX}"
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(
    expected = "a quiet sweep skipped the template table, which held an entry whose styles had gone"
)]
fn a_dead_template_entry_the_skipped_sweep_would_keep_fails_the_debug_check() {
    // Given: compact rows, updated, and an entry whose styles have gone
    let (mut doc, _roots) = page();
    doc.update(viewport()).expect("updates");
    let kept = doc.kept.as_mut().expect("styled");
    kept.shared.templates.insert_dead();

    // When: a quiet update whose other tables drop nothing
    quiet_update(&mut doc);
}
