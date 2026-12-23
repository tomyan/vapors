<script>
// `hole_row.wisp` with `label` and `count` shown through expressions,
// which keep their effects: the control for counting what E544's
// set-once holes save (src/tests/hole_rows.rs).
use crate::tests::hole_probe::{DropLog, Price, record};
#[prop] let index: usize = 0;
#[prop] let live: Signal<u32> = Signal::new(0);
record();
let label = format!("row {index}");
let count = 5;
let price = Price::new(index);
let guard = DropLog::new(index);
</script>

<div><span>{label.clone()}</span><span>{count.to_string()}</span><span>{price}</span><span>{guard}</span><span>{live}</span><b>{label.clone()}</b></div>
