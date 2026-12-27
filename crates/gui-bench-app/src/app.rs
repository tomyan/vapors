//! The window of the `app` scenario or the `list` scenario (`list.rs`).

use crate::bench_app::{BenchApp, BenchAppProps};
use crate::cli::Scenario;
use crate::controls::Controls;
use crate::dashboard::{KPIS, Order, WINDOW, arranged, visible};
use crate::order_parts::PILLS;
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use vapors_app::ElementsApp;
use vapors_elements::Document;
use vapors_platform::WindowOptions;
use vapors_signals::Signal;

/// Opens the window for `scenario`; `--rows` sizes the messages feed and
/// the orders, or the list's rows.
pub fn run(scenario: Scenario) -> Result<(), String> {
    match scenario {
        Scenario::List { count } => {
            let list = crate::list::mount(count);
            open(scenario.title(), &list.document)
        }
        Scenario::App { count } => {
            let app = window_mount(count);
            open(scenario.title(), &app.document)
        }
    }
}

/// The dashboard's document, mounted, with the active nav item.
pub struct Mounted {
    pub document: Rc<RefCell<Document>>,
    #[allow(dead_code)] // read by the tests, which click the nav items
    pub active: Signal<usize>,
    #[allow(dead_code)] // read by the tests, which type into the search input
    pub search: Signal<String>,
    #[allow(dead_code)] // read by the tests, which read the chart's and the filters' state
    pub controls: Controls,
    _root: BenchApp,
}

/// Mounts the dashboard into a fresh document, with `rows` messages.
pub fn mount(rows: usize) -> Mounted {
    mount_with(rows, true)
}

/// [`mount`], with components that compile to a template mounted as
/// instances (`instances`, the default) or node by node, for the tests
/// that hold the two equal.
pub fn mount_with(rows: usize, instances: bool) -> Mounted {
    mount_into(rows, |document| document.set_instances(instances))
}

/// [`mount`] in the E712 proof mode: each order row's root alone.
#[cfg(feature = "e712-node-free")]
pub fn mount_node_free(rows: usize) -> Mounted {
    mount_into(rows, |document| document.set_node_free_proof(true))
}

/// The dashboard a window shows: [`mount`], or in a build with the E712
/// proof mode (feature `e712-node-free`) [`mount_node_free`], so the
/// mode is timed in a full window; a query that cannot answer for a
/// node-free row panics there as in the tests. Tests keep calling
/// [`mount`].
#[cfg(not(feature = "e712-node-free"))]
fn window_mount(rows: usize) -> Mounted {
    mount(rows)
}

/// See the other `window_mount`.
#[cfg(feature = "e712-node-free")]
fn window_mount(rows: usize) -> Mounted {
    mount_node_free(rows)
}

/// [`mount`], with `set_up` run on the document first.
fn mount_into(rows: usize, set_up: impl FnOnce(&mut Document)) -> Mounted {
    let document = Rc::new(RefCell::new(Document::new(crate::fonts::system())));
    set_up(&mut document.borrow_mut());
    let body = document.borrow().body();
    let controls = Controls::new();
    let root = BenchApp::mount(
        &document,
        body,
        BenchAppProps {
            rows,
            controls: controls.into(),
        },
    );
    Mounted {
        document,
        active: root.active,
        search: root.search,
        controls,
        _root: root,
    }
}

/// The heights of metric card `k`'s sparkline bars, in px, by bar: the
/// card binds each as `style:height`.
pub fn spark_heights(k: usize) -> Vec<(usize, f32)> {
    KPIS[k].spark.iter().copied().enumerate().collect()
}

/// The orders the table shows, as indices into `base`: the visible ones
/// (`visible`), arranged by `arranged`. An order's index is its place in
/// `base`, found by its number, which must be unique (a repeat would give
/// two rows one key).
pub fn order_ids(base: &[Order], shown: [bool; PILLS], search: &str, sorted: bool) -> Vec<usize> {
    let mut place: HashMap<u32, usize> = HashMap::new();
    for (i, o) in base.iter().enumerate() {
        let twin = place.insert(o.number, i);
        assert!(
            twin.is_none(),
            "orders {twin:?} and {i} share the number {}: row keys must be unique (cargo test -p gui-bench-app orders_behaviour)",
            o.number
        );
    }
    let kept: Vec<Order> = base
        .iter()
        .filter(|o| visible(o, &shown, search))
        .cloned()
        .collect();
    arranged(kept, sorted)
        .iter()
        .map(|o| place[&o.number])
        .collect()
}

/// Runs the loop over `document` in the spec's window until it closes.
/// The mounted root stays alive in the caller for the loop's length.
fn open(title: &str, document: &Rc<RefCell<Document>>) -> Result<(), String> {
    let app = ElementsApp::new(Rc::clone(document));
    let failure = app.failure();
    vapors_platform::run(options(title), app).map_err(|error| error.to_string())?;
    failure.get().map_or(Ok(()), Err)
}

/// The window the spec asks for: 1280x800, borderless, the app id the
/// runner looks for. The platform refuses to open it where it cannot
/// honour either, so the runner never waits for a window that lacks them.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // WINDOW is whole and positive
pub fn options(title: &str) -> WindowOptions {
    WindowOptions {
        app_name: "vapors-bench".into(),
        title: title.into(),
        width: WINDOW.0 as u32,
        height: WINDOW.1 as u32,
        decorations: false,
        app_id: Some("gui-bench.vapors".into()),
    }
}
