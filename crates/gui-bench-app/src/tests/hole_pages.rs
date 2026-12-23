//! The test pages of `tests/pages/` (E544), compiled against
//! `vapors-elements` as every page is, and how the tests mount them.

#![allow(
    dead_code,
    clippy::needless_pass_by_value,
    reason = "the generated pages' code: the tests use part of its API, and a page whose props are plain values takes them by value as every page does"
)]

include!(concat!(env!("OUT_DIR"), "/pages/wisp.rs"));
