//! The bytes a kept text shaping or layout is estimated to hold, from
//! its text alone: what the text cache's byte budget counts.

/// An entry's estimated bytes, fixed and per byte of its text: a linear
/// fit of the heap bytes a counting allocator measured for 200 runs at
/// each of 4, 16, 64 and 256 bytes, each run one line of five-digit
/// words and spaces (`00042 00042 …`, cut to length, so `0004` at 4;
/// ASCII, left to right) in the bench's `DejaVu Sans` at 14 px and scale
/// 1 (`docs/perf/bounded-text-cache-2026-12-24.md`). Other scripts,
/// fonts and wrapped text were not measured.
const SHAPING_BYTES: (usize, usize) = (2_290, 49);
const LAYOUT_BYTES: (usize, usize) = (1_960, 49);

/// The bytes a shaping of `text` is estimated to hold.
pub(super) fn shaping_estimate(text: &str) -> usize {
    SHAPING_BYTES.0 + SHAPING_BYTES.1 * text.len()
}

/// The bytes a layout of `text` is estimated to hold.
pub(super) fn layout_estimate(text: &str) -> usize {
    LAYOUT_BYTES.0 + LAYOUT_BYTES.1 * text.len()
}
