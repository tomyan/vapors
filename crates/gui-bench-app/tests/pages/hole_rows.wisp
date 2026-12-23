<script>
// A keyed list of hole rows (E544, src/tests/hole_rows.rs): removal,
// moves, reuse and re-insertion, with one reactive prop for all rows.
use super::hole_row::{HoleRow, HoleRowProps};
#[prop] let keys: Signal<Vec<usize>> = Signal::new(Vec::new());
#[prop] let live: Signal<u32> = Signal::new(0);
</script>

<div>{for k in keys.get() key=k}<HoleRow index={k.get()} live={live} />{/for}</div>
