//! Instructions and live heap bytes of compiled templates through mount,
//! first layout, an idle update, a one-row and a ten-row text edit, a
//! search typed (nine rows in ten removed) and cleared (as many mounted
//! again), and cleanup: the measurement behind the region layout path's
//! selection, run on a revision with regions and on one without
//! (E627/E628). A counting global allocator, so a binary of its own.
//! `cargo run --release -p vapors-perf --bin vapors-regions-measure --
//! --template <name>[v] --rows <n>` prints one `regions-measure` line;
//! a `v` suffix varies every text by its row, so no two rows are equal.

use std::alloc::System;
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use stats_alloc::{INSTRUMENTED_SYSTEM, StatsAlloc};
use vapors_dom::{Dom, NodeId};
use vapors_elements::{Document, Viewport};
use vapors_perf::element_memory_run::live_bytes;
use vapors_perf::instructions::InstructionCounter;
use vapors_perf::regions_templates::mount_one;
use vapors_text::FontSystem;

#[path = "regions_measure_profile.rs"]
mod profile;

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const VIEWPORT: Viewport = Viewport {
    width: 1280.0,
    height: 800.0,
    scale: 1.0,
};

type Doc = Rc<RefCell<Document>>;

fn main() {
    if let Err(error) = run() {
        eprintln!(
            "FAIL regions measure: {error}; reproduce: cargo run --release -p vapors-perf --bin vapors-regions-measure -- --template orders --rows 3000"
        );
        std::process::exit(1);
    }
}

fn args() -> Result<(String, usize), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [t, template, r, rows] if t == "--template" && r == "--rows" => {
            let rows = rows.parse().map_err(|e| format!("--rows {rows}: {e}"))?;
            Ok((template.clone(), rows))
        }
        _ => Err(format!(
            "arguments {args:?}: expected --template <name> --rows <n>"
        )),
    }
}

/// Runs `step`, returning `name`'s instructions and the live bytes after.
/// With `MEASURE_STEP` naming it, `perf record --control` records it alone.
fn step(
    counter: &mut InstructionCounter,
    name: &str,
    step: impl FnOnce(),
) -> Result<String, String> {
    let window = std::env::var("MEASURE_STEP").is_ok_and(|chosen| chosen == name);
    if window {
        perf_control("enable")?;
    }
    let before = counter.read()?;
    step();
    let after = counter.read()?;
    if window {
        perf_control("disable")?;
    }
    Ok(format!("{name}={}/{}", after - before, live_bytes(GLOBAL)))
}

fn run() -> Result<(), String> {
    let (template, rows) = args()?;
    let (name, varied) = template
        .strip_suffix('v')
        .map_or((template.as_str(), false), |base| (base, true));
    let mut counter = InstructionCounter::open()?;
    let doc: Doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    let mut parts: Vec<Box<dyn Any>> = Vec::new();
    let mut out = vec![step(&mut counter, "mount", || {
        parts = mount(&doc, name, rows, varied);
    })?];
    out.push(step(&mut counter, "first", || update(&doc))?);
    out.push(step(&mut counter, "idle", || update(&doc))?);
    if let Ok(chosen) = std::env::var("PROFILE_STEP") {
        return profile::repeat(&mut counter, &chosen, rows, &|step, words| match step {
            "idle" => update(&doc),
            // the widths alternate, as the edits' texts do
            "narrow" => update_at(
                &doc,
                if words.ends_with('a') {
                    1000.0
                } else {
                    VIEWPORT.width
                },
            ),
            "edit1" => edit_to(&doc, std::iter::once(rows / 2), words),
            _ => edit_to(&doc, (0..10).map(|i| i * rows / 10 + 1), words),
        });
    }
    out.push(step(&mut counter, "edit1", || {
        edit(&doc, std::iter::once(rows / 2));
    })?);
    out.push(step(&mut counter, "edit10", || {
        edit(&doc, (0..10).map(|i| i * rows / 10 + 1));
    })?);
    out.push(step(&mut counter, "type", || type_search(&doc))?);
    out.push(step(&mut counter, "clear", || {
        parts.extend(mount(&doc, name, rows - rows.div_ceil(10), varied));
        update(&doc);
    })?);
    out.push(step(&mut counter, "cleanup", move || drop((parts, doc)))?);
    println!(
        "regions-measure template={template} rows={rows} {} hwm_kb={}",
        out.join(" "),
        peak_rss_kb()?
    );
    Ok(())
}

fn mount(doc: &Doc, name: &str, rows: usize, varied: bool) -> Vec<Box<dyn Any>> {
    let body = doc.borrow().body();
    let first = doc.borrow().children(body).len();
    let mounted = (0..rows).map(|_| mount_one(doc, body, name)).collect();
    if varied {
        vary(&mut doc.borrow_mut(), first);
    }
    mounted
}

/// Every text under body's children from `first` on ends in its row.
fn vary(doc: &mut Document, first: usize) {
    for (row, top) in doc.children(doc.body()).into_iter().enumerate().skip(first) {
        for text in texts(doc, top) {
            let now = doc.current_text(text).unwrap_or_default().to_owned();
            doc.set_text(text, &format!("{now} {row}"));
        }
    }
}

fn texts(doc: &Document, top: NodeId) -> Vec<NodeId> {
    let (mut stack, mut found) = (vec![top], Vec::new());
    while let Some(node) = stack.pop() {
        if doc.current_text(node).is_some() {
            found.push(node);
        }
        stack.extend(doc.children(node).into_iter().rev());
    }
    found
}

fn edit(doc: &Doc, rows: impl Iterator<Item = usize>) {
    edit_to(doc, rows, "edited");
}

/// Sets the first text of each of `rows` to `words`, then updates.
fn edit_to(doc: &Doc, rows: impl Iterator<Item = usize>, words: &str) {
    {
        let mut doc = doc.borrow_mut();
        let body = doc.children(doc.body());
        for row in rows {
            let text = texts(&doc, body[row])[0];
            doc.set_text(text, words);
        }
    }
    update(doc);
}

fn type_search(doc: &Doc) {
    {
        let mut doc = doc.borrow_mut();
        for (row, node) in doc.children(doc.body()).into_iter().enumerate() {
            if row % 10 != 0 {
                doc.remove(node);
            }
        }
    }
    update(doc);
}

fn update(doc: &Doc) {
    doc.borrow_mut().update(VIEWPORT).expect("updates");
}

/// An update at `width`, the viewport's other measures kept.
fn update_at(doc: &Doc, width: f32) {
    let viewport = Viewport { width, ..VIEWPORT };
    doc.borrow_mut().update(viewport).expect("updates");
}

/// Writes `command` to perf's control fifo (`PERF_CTL_FIFO`) and waits
/// for its acknowledgement (`PERF_ACK_FIFO`).
pub(crate) fn perf_control(command: &str) -> Result<(), String> {
    use std::io::{Read, Write};
    let path = |name: &str| {
        std::env::var(name).map_err(|_| {
            format!("MEASURE_STEP set without {name}: give perf record --control fifo:<ctl>,<ack>")
        })
    };
    let mut control = std::fs::OpenOptions::new()
        .write(true)
        .open(path("PERF_CTL_FIFO")?)
        .map_err(|e| format!("perf control fifo: {e}"))?;
    control
        .write_all(format!("{command}\n").as_bytes())
        .map_err(|e| format!("perf control: {e}"))?;
    let mut ack = [0u8; 5];
    let mut fifo =
        std::fs::File::open(path("PERF_ACK_FIFO")?).map_err(|e| format!("perf ack fifo: {e}"))?;
    fifo.read_exact(&mut ack)
        .map_err(|e| format!("perf ack: {e}"))
}

fn peak_rss_kb() -> Result<String, String> {
    let status = std::fs::read_to_string("/proc/self/status")
        .map_err(|e| format!("/proc/self/status: {e}"))?;
    let line = status
        .lines()
        .find(|l| l.starts_with("VmHWM:"))
        .ok_or("no VmHWM in /proc/self/status")?;
    line.split_whitespace()
        .nth(1)
        .map(str::to_owned)
        .ok_or_else(|| format!("no value in {line:?}"))
}
