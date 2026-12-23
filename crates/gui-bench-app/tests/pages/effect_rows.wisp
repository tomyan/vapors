<script>
// A keyed list of control rows (src/tests/hole_rows.rs).
use super::effect_row::{EffectRow, EffectRowProps};
#[prop] let keys: Signal<Vec<usize>> = Signal::new(Vec::new());
#[prop] let live: Signal<u32> = Signal::new(0);
</script>

<div>{for k in keys.get() key=k}<EffectRow index={k.get()} live={live} />{/for}</div>
