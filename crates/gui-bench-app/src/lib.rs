//! vapors under gui-bench, as a library: the dashboard and the list that
//! `vapors-bench` (`main.rs`) shows, one window per run for the scenario
//! the command line names (`docs/decisions/2026-11-19-gui-bench.md`). Slice
//! s1 builds the window and the sidebar (s1b the top bar and the cards, s2
//! the chart and the filters, s2b the orders, s3b the live switch; the `list`
//! scenario is vapors' `VirtualList`, `list.rs`; see `FLAGS.md` for parts built
//! by hand).

#![allow(
    clippy::missing_panics_doc,
    reason = "a generated mount of MessageCard panics on a colour outside AVATAR_COLORS, as it must, and the generated function has no doc to put `# Panics` in"
)]

mod app;
mod chart_bars;
#[allow(clippy::all, clippy::pedantic, dead_code)] // vendored unchanged; docs/gui-bench/spec/NOTICE.md
#[path = "../../../docs/gui-bench/spec/cli.rs"]
mod cli;
mod controls;
#[allow(clippy::all, clippy::pedantic, dead_code)] // vendored unchanged; docs/gui-bench/spec/NOTICE.md
#[path = "../../../docs/gui-bench/spec/dashboard.rs"]
mod dashboard;
mod data_colours;
mod fonts;
mod headless;
mod list;
mod live;
pub mod microbench;
mod microbench_rename;
mod microbench_work;
mod order_parts;
include!(concat!(env!("OUT_DIR"), "/wisp.rs"));
#[cfg(test)]
mod spec_tests;
#[cfg(test)]
mod tests;

/// Opens the window for the scenario the command line names (gui-bench's
/// `cli::from_env`), and exits with status 2 and the reason if it cannot.
pub fn run_from_env() {
    let scenario = cli::from_env("vapors-bench");
    if let Err(message) = app::run(scenario) {
        eprintln!("vapors-bench: {message}");
        std::process::exit(2);
    }
}
