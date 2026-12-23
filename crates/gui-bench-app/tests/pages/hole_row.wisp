<script>
// A row whose holes take each path (E544, src/tests/hole_rows.rs):
// `label` and `count` are set once on Document (a String and an
// unannotated integer); `price` is an author type whose Display reads a
// signal, and `guard` one whose drop is logged, so both keep their
// effects; `live` is a reactive prop and keeps its effect. `label` is
// shown twice, so a plain name stays usable after its hole.
use crate::tests::hole_probe::{DropLog, Price, record};
#[prop] let index: usize = 0;
#[prop] let live: Signal<u32> = Signal::new(0);
record();
let label = format!("row {index}");
let count = 5;
let price = Price::new(index);
let guard = DropLog::new(index);
</script>

<div><span>{label}</span><span>{count}</span><span>{price}</span><span>{guard}</span><span>{live}</span><b>{label}</b></div>
