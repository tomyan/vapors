<script>
// A row whose only dom holders are holes set once on Document and a
// listener whose closure owns a clone of a DropLog (E554,
// src/tests/listen_rows.rs).
use crate::tests::hole_probe::DropLog;
#[prop] let index: usize = 0;
let number = format!("#{index}");
let name = String::from("Ada");
let held = DropLog::new(index);
</script>

<div><span>{number}</span><span>{name}</span><button onclick={|_| { let _ = &held; }}>x</button></div>
