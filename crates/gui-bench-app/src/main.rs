//! vapors under gui-bench: one window per run that shows the scenario the
//! command line names (`docs/decisions/2026-11-19-gui-bench.md`). The
//! dashboard and the list are the library's (`lib.rs`).

fn main() {
    vapors_gui_bench_app::run_from_env();
}
