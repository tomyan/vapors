//! E712 measurement, ignored outside its runner: each step's work at
//! 3,000 orders split into the edit (the handlers' synchronous effects),
//! the next update, and the drain of what the document and the signals
//! held, with holding on as `ElementsApp` turns it on (the E707 split,
//! with scrolling, a hover and an idle frame added). Callgrind collects
//! inside `e712_measured`, one dump per part, in the order of the log's
//! `step` lines. After each step it prints what is alive: document
//! nodes, owners and reactive nodes, and the shown rows.
use crate::app::{Mounted, mount_with};
use crate::headless::{by_class, centre_of, refresh};
use std::time::Instant;
use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;

const STEPS: [&str; 14] = [
    "type-z",
    "clear-z",
    "type-n",
    "clear-n",
    "sort-on",
    "sort-off",
    "pill-off",
    "pill-on",
    "scroll-page",
    "scroll-end",
    "scroll-top",
    "hover-row",
    "edit-one-node",
    "idle",
];

/// Where the pointer goes for the steps that use it.
struct Points {
    sort: [f32; 2],
    orders: [f32; 2],
    row: [f32; 2],
}

#[inline(never)]
/// `target`: the node `edit-one-node` writes, found before the measured
/// part.
fn e712_edit(mounted: &Mounted, step: &str, at: &Points, target: Option<NodeId>) {
    match step {
        "type-z" => mounted.search.set("z".into()),
        "type-n" => mounted.search.set("n".into()),
        "clear-z" | "clear-n" => mounted.search.set(String::new()),
        "sort-on" | "sort-off" => {
            Document::pointer_moved(&mounted.document, at.sort);
            Document::pointer_pressed(&mounted.document, at.sort);
            Document::pointer_released(&mounted.document, at.sort);
        }
        "pill-off" => mounted.controls.shown[1].set(false),
        "pill-on" => mounted.controls.shown[1].set(true),
        "scroll-page" => scroll(mounted, at.orders, 600.0),
        "scroll-end" => scroll(mounted, at.orders, 1.0e6),
        "scroll-top" => scroll(mounted, at.orders, -1.0e6),
        "hover-row" => Document::pointer_moved(&mounted.document, at.row),
        "edit-one-node" => edit_one_node(mounted, target),
        "idle" => {}
        other => panic!("e712: unknown step {other}"),
    }
}

/// The text a step writes into one row's status pill.
const EDITED: &str = "Edited";

/// One row's status pill text set by a Dom call: in the E712
/// proof mode it names a node-free row's reserved id, which makes that
/// row ordinary first (R4); node by node it is one text node's write.
fn edit_one_node(mounted: &Mounted, target: Option<NodeId>) {
    let text = target.expect("edit-one-node's target, found before the measured part");
    mounted.document.borrow_mut().set_text(text, EDITED);
}

/// The fourth shown row's pill text node.
fn pill_text(doc: &Document) -> NodeId {
    doc.children(by_class(doc, "pill")[3])[0]
}

/// After `edit-one-node`: the pill reads the edit and every row is still
/// shown, outside the measured parts.
fn check_edited(mounted: &Mounted, rows: usize) {
    let doc = mounted.document.borrow();
    assert_eq!(
        doc.current_text(pill_text(&doc)),
        Some(EDITED),
        "e712: the edited pill"
    );
    assert_eq!(
        order_rows(&doc),
        rows,
        "e712: the rows shown after one row's edit"
    );
}

/// The order rows shown, node-free or not (a node-free row's
/// descendants answer `elements` since E712 R2).
fn order_rows(doc: &Document) -> usize {
    by_class(doc, "order-row").len()
}

fn scroll(mounted: &Mounted, point: [f32; 2], dy: f32) {
    let moved = mounted.document.borrow_mut().scroll_by(point, [0.0, dy]);
    assert!(moved, "e712: the orders list did not scroll at {point:?}");
}

#[inline(never)]
fn e712_update(mounted: &Mounted) {
    refresh(mounted);
}

#[inline(never)]
fn e712_drain(mounted: &Mounted) -> usize {
    let mut calls = 0;
    loop {
        calls += 1;
        let _ = vapors_signals::reclaim(usize::MAX);
        let left = mounted.document.borrow_mut().reclaim(usize::MAX);
        if !left && vapors_signals::held_count() == 0 {
            return calls;
        }
        assert!(calls < 100, "e712: the drain did not end");
    }
}

/// The one function Callgrind collects inside, so each part is one dump.
#[inline(never)]
pub(super) fn e712_measured(part: &mut dyn FnMut()) {
    part();
}

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e3
}

/// The measured mount: in the proof mode each row's root alone.
fn mount_proof(instances: bool) -> Mounted {
    if !node_free() {
        return mount_with(3000, instances);
    }
    #[cfg(feature = "e712-node-free")]
    {
        println!(
            "e712 node-free proof mode: a query reaching a node-free root panics, so a run that ends ran none"
        );
        crate::app::mount_node_free(3000)
    }
    #[cfg(not(feature = "e712-node-free"))]
    unreachable!("node_free() refuses the mode without the feature")
}

/// Every node under the root, the root included.
fn document_nodes(doc: &Document) -> usize {
    let mut stack: Vec<NodeId> = vec![doc.root()];
    let mut count = 0;
    while let Some(node) = stack.pop() {
        count += 1;
        stack.extend(doc.children(node));
    }
    count
}

fn alive(mounted: &Mounted) -> String {
    let doc = mounted.document.borrow();
    let live = vapors_signals::live_counts();
    let (nodes, rows) = shown(&doc);
    let compact = doc.compact_counts();
    format!(
        "nodes {nodes} owners {} reactive {} rows {rows} rss_kib {}{} compact {}",
        live.owners,
        live.nodes,
        resident_kib(),
        slots(&doc),
        compact_line(&compact)
    )
}

/// The compact counters, cumulative since the mount began, as
/// `key=value` pairs: a step's own counts are the difference from the
/// line before (`Document::compact_counts`).
fn compact_line(counts: &vapors_elements::CompactCounts) -> String {
    format!(
        "instances={} mounted={} refused_mount={} refused_style={} invalidated={} \
         materialised_by_mutation={} late_refusals={} live={}",
        counts.instances,
        counts.mounted,
        counts.refused_mount,
        counts.refused_style,
        counts.invalidated,
        counts.materialised_by_mutation,
        counts.late_refusals,
        counts.live
    )
}

/// The process's resident set, KiB (`/proc/self/status` `VmRSS`); a
/// panic where the line is missing, naming the file.
fn resident_kib() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").expect("/proc/self/status");
    let line = status.lines().find(|line| line.starts_with("VmRSS:"));
    let line = line.expect("a VmRSS line in /proc/self/status");
    line.split_whitespace()
        .nth(1)
        .and_then(|kib| kib.parse().ok())
        .expect("VmRSS in KiB")
}

/// The reserved ids and the arena's slots (E712 R1), in the proof mode.
#[cfg(feature = "e712-node-free")]
fn slots(doc: &Document) -> String {
    let (bytes, used, allocated) = doc.slot_bytes();
    format!(
        " reserved {} slot_bytes {bytes} slots {used}/{allocated}",
        doc.reserved_slots()
    )
}

#[cfg(not(feature = "e712-node-free"))]
fn slots(_: &Document) -> String {
    String::new()
}

/// The document's nodes and its order rows. In the E712 proof mode a
/// walk would reach a node-free root, which refuses (panics): the arena
/// is counted and the roots listed with no query.
fn shown(doc: &Document) -> (usize, usize) {
    #[cfg(feature = "e712-node-free")]
    if node_free() {
        return (doc.live_nodes(), doc.node_free_roots());
    }
    (document_nodes(doc), by_class(doc, "order-row").len())
}

/// Whether this run is the E712 proof mode (`E712_NODE_FREE=1`, with
/// the e712-node-free feature).
fn node_free() -> bool {
    let asked = std::env::var("E712_NODE_FREE").is_ok_and(|v| v == "1");
    assert!(
        !asked || cfg!(feature = "e712-node-free"),
        "E712_NODE_FREE=1 needs the e712-node-free feature: cargo test -p vapors-gui-bench-app --features e712-node-free"
    );
    asked
}

fn points(mounted: &Mounted) -> Points {
    Points {
        sort: centre_of(mounted, "sort", 0),
        orders: centre_of(mounted, "order-row", 2),
        row: centre_of(mounted, "order-row", 3),
    }
}

#[test]
#[ignore = "E712 measurement, 3,000 rows: run by its runner with --include-ignored"]
fn e712_work() {
    let cycles: usize = std::env::var("E712_CYCLES").map_or(5, |c| c.parse().expect("E712_CYCLES"));
    // E712_INSTANCES=0 mounts node by node: the same binary's control
    let instances = std::env::var("E712_INSTANCES").map_or(true, |v| v != "0");
    println!("e712 instances {instances}");
    // the points come from an ordinary mount: in the proof mode a lookup
    // by class would reach a node-free root and refuse (its roots stand
    // where an ordinary mount's do)
    let at = {
        let ordinary = mount_with(3000, instances);
        refresh(&ordinary);
        points(&ordinary)
    };
    let mounted = mount_proof(instances);
    refresh(&mounted);
    mounted.document.borrow_mut().hold_freed(true);
    vapors_signals::hold_disposed(true);
    e712_drain(&mounted);
    eprintln!("mounted {}", alive(&mounted));
    for cycle in 0..cycles {
        for step in STEPS {
            let rows = (step == "edit-one-node").then(|| order_rows(&mounted.document.borrow()));
            let target = (step == "edit-one-node").then(|| pill_text(&mounted.document.borrow()));
            let start = Instant::now();
            e712_measured(&mut || e712_edit(&mounted, step, &at, target));
            let edit_ms = ms(start);
            let start = Instant::now();
            e712_measured(&mut || e712_update(&mounted));
            let update_ms = ms(start);
            let start = Instant::now();
            let mut calls = 0;
            e712_measured(&mut || calls = e712_drain(&mounted));
            let drain_ms = ms(start);
            eprintln!(
                "step {cycle} {step} edit {edit_ms:.3} update {update_ms:.3} drain {drain_ms:.3} calls {calls} {}",
                alive(&mounted)
            );
            if let Some(rows) = rows {
                check_edited(&mounted, rows);
            }
            #[cfg(feature = "e712-diag")]
            for (ask, count) in vapors_elements::Document::e712_asks_taken() {
                eprintln!("  asks {step}: {count} {ask}");
            }
        }
    }
    vapors_signals::hold_disposed(false);
    mounted.document.borrow_mut().hold_freed(false);
}
