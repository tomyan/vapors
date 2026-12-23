//! An ordinary-markup fixture of positioned boxes, independent of
//! gui-bench: rows, each relatively positioned and holding an absolutely
//! positioned tag, and a badge put in before every row's tag while
//! `marked` is on (`ui/layer_rows.wisp`, [`layer_rows::LayerRows`]). The
//! badges are positioned with `z-index: auto`, under several rows in one
//! update: the order splice's case of entry 321. A second page puts each
//! badge in after its row's tag, the last child, so no kept layer follows
//! it and the splice places it after the tag
//! (`ui/layer_rows_after.wisp`, [`layer_rows_after::LayerRowsAfter`]).
//! Its tests count the splice (`tests/layer_rows_counts.rs`) and draw
//! the rows with `ElementsApp` against full draws
//! (`tests/gpu_layer_rows.rs`).

include!(concat!(env!("OUT_DIR"), "/wisp.rs"));
