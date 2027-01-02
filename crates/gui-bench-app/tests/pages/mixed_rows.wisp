<script>
// Keyed rows of one mixed kind (src/tests/mixed_rows*.rs): `kind`
// numbers the six rows by cell count, then dynamic children (1 cell:
// 0, 1, 3 dynamic children; 4 cells: the same).
use crate::tests::mixed_controls::MixedControls;
use super::mixed_s1_d0::{MixedS1D0, MixedS1D0Props};
use super::mixed_s1_d1::{MixedS1D1, MixedS1D1Props};
use super::mixed_s1_d3::{MixedS1D3, MixedS1D3Props};
use super::mixed_s4_d0::{MixedS4D0, MixedS4D0Props};
use super::mixed_s4_d1::{MixedS4D1, MixedS4D1Props};
use super::mixed_s4_d3::{MixedS4D3, MixedS4D3Props};
#[prop] let kind: usize = 0;
#[prop] let keys: Signal<Vec<usize>> = Signal::new(Vec::new());
#[prop] let controls: MixedControls;
</script>

<div class="rows">
  {if kind == 0}{for k in keys.get() key=k}<MixedS1D0 index={k.get()} />{/for}{/if}
  {if kind == 1}{for k in keys.get() key=k}<MixedS1D1 index={k.get()} controls={controls} />{/for}{/if}
  {if kind == 2}{for k in keys.get() key=k}<MixedS1D3 index={k.get()} controls={controls} />{/for}{/if}
  {if kind == 3}{for k in keys.get() key=k}<MixedS4D0 index={k.get()} />{/for}{/if}
  {if kind == 4}{for k in keys.get() key=k}<MixedS4D1 index={k.get()} controls={controls} />{/for}{/if}
  {if kind == 5}{for k in keys.get() key=k}<MixedS4D3 index={k.get()} controls={controls} />{/for}{/if}
</div>
