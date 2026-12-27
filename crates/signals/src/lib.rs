//! Signals, memos, effects, batches and owner scopes.
//!
//! The semantics are Leptos's (`reactive_graph`): a signal write marks
//! its readers dirty and their readers "check"; a memo recomputes only
//! when read and only when a source actually changed, so a diamond runs
//! once; effects run synchronously after the write, or after the
//! outermost batch, in creation order.
//!
//! The graph lives in one thread-local runtime with no locks, because
//! the UI thread owns it: components mount, signals change and effects
//! patch the element tree on that thread alone. The automation API
//! posts closures to the UI thread rather than touching the graph from
//! another one. The same code runs on native and on wasm32, where there
//! is one thread anyway.
//!
//! Refusals are values, not panics, wherever a value can be returned:
//! [`Signal::try_get`] on a disposed signal and a read that closes a
//! memo cycle both return an [`Error`] naming the node and where it was
//! created. The panicking conveniences (`get`, `set`) carry the same
//! message.

mod access;
mod derived;
mod effect;
mod error;
mod executor;
mod flush;
mod guard;
mod live;
mod memo;
mod node;
mod owned;
mod owner;
mod propagate;
mod read_signal;
mod reclaim;
mod run;
mod runtime;
mod signal;
mod signal_convenience;
mod task;
mod track;
mod trigger;
mod wake;

pub use effect::Effect;
pub use error::{Error, Kind, NodeInfo};
pub use executor::set_wake_hook;
pub use flush::batch;
#[doc(hidden)]
pub use live::{LiveCounts, live_counts};
pub use memo::Memo;
#[doc(hidden)]
pub use owned::owner_entries_scanned;
pub use owner::{Owner, on_cleanup, unowned};
pub use read_signal::ReadSignal;
pub use reclaim::{held_count, hold_disposed, reclaim};
pub use run::{Ran, run_ready};
pub use signal::Signal;
pub use task::{Deadline, Task, spawn};
pub use track::untrack;
pub use trigger::Trigger;
