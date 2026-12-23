<script>
// A keyed list of text rows, optionally inside an `{if}` (E544,
// src/tests/text_rows.rs).
use super::text_row::{TextRow, TextRowProps};
#[prop] let keys: Signal<Vec<usize>> = Signal::new(Vec::new());
#[prop] let shown: Signal<bool> = Signal::new(true);
</script>

<div>{if shown.get()}<section>{for k in keys.get() key=k}<TextRow index={k.get()} />{/for}</section>{/if}</div>
