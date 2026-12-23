//! Compiles the components in `ui/` into `OUT_DIR/wisp.rs`, and the test
//! pages in `tests/pages/` into `OUT_DIR/pages/wisp.rs` (included only by
//! the tests, `src/tests/hole_pages.rs`).
fn main() {
    vapors_compiler::build::compile_dir("ui");
    vapors_compiler::build::compile_dir_under("tests/pages", "pages");
}
