//! `calc()` values that still hold a % term after the cascade: Taffy
//! holds each as an opaque handle (the address of the computed `Calc`,
//! never dereferenced) and asks for its value against a basis during
//! layout. This is the table it asks: clones of the calcs, by the
//! address they had while the computed styles were alive.

use std::cell::RefCell;
use std::collections::HashMap;

use vapors_css::cascade::ComputedStyle;
use vapors_css::value::{Calc, Context, Value};
use vapors_dom::NodeId;

use crate::style::Counted;

/// One calc, how many elements hold it, and one of them for a failure
/// to name.
struct Entry {
    calc: Calc,
    /// The distinct elements that registered this handle in this
    /// generation: elements that share one style share its calcs.
    owners: usize,
    /// Which allocation at this address the entry is for (`register`).
    generation: u64,
    /// The latest owner registered and the element as errors name it
    /// (`<div class="panel">`); `None` once that owner is forgotten
    /// while others still hold the calc.
    named: Option<(NodeId, String)>,
    property: &'static str,
}

/// A handle an element registered, and the generation of the entry it
/// registered under.
#[derive(Clone, Copy)]
struct Held {
    handle: usize,
    generation: u64,
}

/// The calcs of every styled element, by handle, kept between updates
/// with the styles they point into: a retained box holds the handles
/// of the style its element had when it was built.
#[derive(Default)]
pub(crate) struct Calcs {
    by_handle: HashMap<usize, Entry>,
    by_node: HashMap<NodeId, Vec<Held>>,
    /// The generation the last new entry took.
    generation: u64,
    failure: RefCell<Option<String>>,
}

impl Calcs {
    /// Replaces `node`'s calcs with those in `style`, keyed by the
    /// address Taffy is given; `element` describes the element, called
    /// only when it has one.
    pub(crate) fn set(
        &mut self,
        node: NodeId,
        style: &ComputedStyle,
        element: impl Fn() -> String,
    ) {
        self.forget(node);
        for (property, value) in style.iter() {
            if let Some(calc) = layout_calc(value) {
                self.register(node, handle(calc), calc, property.name(), &element);
            }
        }
    }

    /// Records that `node`'s `property` is `calc`, which layout asks for
    /// by `handle`. An element registered again is still one owner.
    fn register(
        &mut self,
        node: NodeId,
        handle: usize,
        calc: &Calc,
        property: &'static str,
        element: &impl Fn() -> String,
    ) {
        if self.holds(node, handle) {
            return;
        }
        let generation = self.owned(handle, calc, property, || (node, element()));
        self.by_node
            .entry(node)
            .or_default()
            .push(Held { handle, generation });
    }

    /// Whether `node` is an owner of the entry `handle` names now.
    fn holds(&self, node: NodeId, handle: usize) -> bool {
        let Some(entry) = self.by_handle.get(&handle) else {
            return false;
        };
        let current = |held: &Held| held.handle == handle && held.generation == entry.generation;
        self.by_node
            .get(&node)
            .is_some_and(|held| held.iter().any(current))
    }

    /// One more owner of `calc` at `handle`; its entry's generation. The
    /// entry there is joined when it holds the same calc; one holding
    /// another is for an allocation freed since, whose owners are
    /// forgotten later in the same pass (every style is replaced before
    /// any is kept again), so a new generation starts.
    fn owned(
        &mut self,
        handle: usize,
        calc: &Calc,
        property: &'static str,
        named: impl FnOnce() -> (NodeId, String),
    ) -> u64 {
        if let Some(entry) = self
            .by_handle
            .get_mut(&handle)
            .filter(|entry| entry.calc == *calc)
        {
            entry.owners += 1;
            entry.named.get_or_insert_with(named);
            return entry.generation;
        }
        self.generation += 1;
        let entry = Entry {
            calc: calc.clone(),
            owners: 1,
            generation: self.generation,
            named: Some(named()),
            property,
        };
        self.by_handle.insert(handle, entry);
        self.generation
    }

    /// [`Calcs::set`] for a kept style allocation: one that holds no
    /// calc (`Counted::holds_calc`, decided when it was made) only drops
    /// `node`'s calcs, without a scan of its longhands. The debug check
    /// after each update (`assert_calcs_kept`) scans every element's
    /// style with `set` and fails when the two disagree.
    pub(crate) fn set_kept(&mut self, node: NodeId, style: &Counted, element: impl Fn() -> String) {
        if style.holds_calc() {
            #[cfg(test)]
            SCANNED.with(|count| count.set(count.get() + 1));
            self.set(node, style, element);
        } else {
            self.forget(node);
        }
    }

    /// Drops `node` as an owner of its calcs; a calc goes with its last
    /// owner.
    pub(crate) fn forget(&mut self, node: NodeId) {
        // no element has a calc on most pages, and every element styled
        // or removed comes through here
        if self.by_node.is_empty() {
            return;
        }
        for held in self.by_node.remove(&node).unwrap_or_default() {
            self.release(node, held);
        }
    }

    /// `node` no longer owns `held`. An entry of another generation is
    /// another allocation's, which took the address since; with none,
    /// that allocation's owners have all gone too.
    fn release(&mut self, node: NodeId, held: Held) {
        let Some(entry) = self.by_handle.get_mut(&held.handle) else {
            return;
        };
        if entry.generation != held.generation {
            return;
        }
        entry.owners -= 1;
        if entry.owners == 0 {
            self.by_handle.remove(&held.handle);
        } else if entry
            .named
            .as_ref()
            .is_some_and(|(named, _)| *named == node)
        {
            entry.named = None;
        }
    }

    /// The handles held, for the tests that read the table in a debug
    /// build (the debug check compares [`Calcs::owners`]).
    #[cfg(all(test, debug_assertions))]
    pub(crate) fn handles(&self) -> std::collections::BTreeSet<usize> {
        self.by_handle.keys().copied().collect()
    }

    /// Each handle held and its owners, for a debug build's check
    /// against calcs collected afresh.
    #[cfg(debug_assertions)]
    pub(crate) fn owners(&self) -> std::collections::BTreeMap<usize, usize> {
        let owners = |(&handle, entry): (&usize, &Entry)| (handle, entry.owners);
        self.by_handle.iter().map(owners).collect()
    }

    /// Clears the last update's failure, before layout asks again.
    pub(crate) fn begin(&self) {
        self.failure.borrow_mut().take();
    }

    /// The value of the calc with `handle` when % means `basis` px. A
    /// handle not in the table, or a calc that does not evaluate (a
    /// division by zero), is recorded as the layout's failure and lays
    /// out as 0; `failure` then refuses the update.
    #[allow(clippy::cast_possible_truncation)] // CSS lengths are far inside f32
    pub(crate) fn resolve(&self, handle_ptr: *const (), basis: f32) -> f32 {
        let Some(entry) = self.by_handle.get(&(handle_ptr as usize)) else {
            self.fail(format!(
                "layout asked for a calc() it was never given (handle {handle_ptr:p})"
            ));
            return 0.0;
        };
        match entry.calc.evaluate(&context(basis)) {
            Ok(px) => px as f32,
            Err(error) => {
                let element = (entry.named.as_ref())
                    .map_or("an element sharing this style", |(_, element)| element);
                self.fail(format!(
                    "{element}: `{}: {}` does not evaluate when % is {basis} px: {error}",
                    entry.property,
                    Value::Calc(entry.calc.clone()).to_css()
                ));
                0.0
            }
        }
    }

    fn fail(&self, message: String) {
        self.failure.borrow_mut().get_or_insert(message);
    }

    /// The first failure, if any calc did not resolve.
    pub(crate) fn failure(&self) -> Option<String> {
        self.failure.borrow().clone()
    }
}

#[cfg(test)]
thread_local! {
    static SCANNED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many kept styles this thread has scanned for calcs
/// (`Calcs::set_kept`), for the tests that hold that a style without a
/// calc is not scanned (`calcs_scan_tests.rs`).
#[cfg(test)]
pub(crate) fn scanned() -> usize {
    SCANNED.with(std::cell::Cell::get)
}

/// The calc layout resolves through the kept calcs by its address
/// (`Amount::Calc`): a longhand's top-level `calc()`, which the cascade
/// leaves unresolved only when it has a % term. The one answer to
/// whether a style holds a calc handle (`Counted::holds_calc`,
/// `Calcs::set`).
pub(crate) fn layout_calc(value: &Value) -> Option<&Calc> {
    match value {
        Value::Calc(calc) => Some(calc),
        _ => None,
    }
}

/// The handle Taffy holds for `calc`: its address.
fn handle(calc: &Calc) -> usize {
    std::ptr::from_ref(calc) as usize
}

/// Only `%` is left in a computed calc: the cascade resolved every other
/// unit, so the rest of the context is never read.
fn context(basis: f32) -> Context {
    Context {
        font_size: 0.0,
        root_font_size: 0.0,
        viewport_width: 0.0,
        viewport_height: 0.0,
        zero_advance: 0.0,
        percent_base: Some(f64::from(basis)),
    }
}

// `handles` is a debug build's
#[cfg(all(test, debug_assertions))]
#[path = "calcs_forget_tests.rs"]
mod forget_tests;

#[cfg(test)]
#[path = "calcs_scan_tests.rs"]
mod scan_tests;

#[cfg(test)]
#[path = "calcs_owners_tests.rs"]
mod owners_tests;

#[cfg(test)]
#[path = "calcs_shared_tests.rs"]
mod shared_tests;
