<script>
// A row whose only bindings are holes set once on Document (E544,
// src/tests/text_rows.rs): its disposal holds their shared dom clone.
use crate::tests::hole_probe::record;
#[prop] let index: usize = 0;
record();
let number = format!("#{index}");
let name = String::from("Ada");
</script>

<div><span>{number}</span><span>{name}</span></div>
