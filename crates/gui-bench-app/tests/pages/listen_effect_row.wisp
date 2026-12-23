<script>
// listen_row.wisp with every hole an effect: the control (E554).
use crate::tests::hole_probe::DropLog;
#[prop] let index: usize = 0;
let number = format!("#{index}");
let name = String::from("Ada");
let held = DropLog::new(index);
</script>

<div><span>{number.clone()}</span><span>{name.clone()}</span><button onclick={move |_| { let _ = &held; }}>x</button></div>
