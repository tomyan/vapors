<script>
// listen_rows.wisp over the control rows (E554).
use super::listen_effect_row::{ListenEffectRow, ListenEffectRowProps};
#[prop] let keys: Signal<Vec<usize>> = Signal::new(Vec::new());
#[prop] let shown: Signal<bool> = Signal::new(true);
</script>

<div>{if shown.get()}<section>{for k in keys.get() key=k}<ListenEffectRow index={k.get()} />{/for}</section>{/if}</div>
