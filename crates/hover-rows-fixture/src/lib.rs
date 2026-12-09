//! An ordinary-markup hover fixture, independent of gui-bench: three rows
//! of plain markup whose `:hover` rule sets only `background-color`
//! (`ui/hover_rows.wisp`, [`hover_rows::HoverRows`]). Its test draws them
//! with `ElementsApp` against full draws (`tests/gpu_hover_rows.rs`).

include!(concat!(env!("OUT_DIR"), "/wisp.rs"));
