<script>
// Keyed listen rows inside an `{if}` (E554, src/tests/listen_rows.rs).
use super::listen_row::{ListenRow, ListenRowProps};
#[prop] let keys: Signal<Vec<usize>> = Signal::new(Vec::new());
#[prop] let shown: Signal<bool> = Signal::new(true);
</script>

<div>{if shown.get()}<section>{for k in keys.get() key=k}<ListenRow index={k.get()} />{/for}</section>{/if}</div>
