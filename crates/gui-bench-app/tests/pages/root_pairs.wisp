<script>
// `RootPair` held in an `{if}` and, keyed, in a `{for}`, so hiding,
// showing and removing them detaches its roots (src/tests/root_pair*.rs).
use super::root_pair::{RootPair, RootPairProps};
#[prop] let shown: Signal<bool> = Signal::new(true);
#[prop] let keys: Signal<Vec<usize>> = Signal::new(Vec::new());
</script>

<style>
/* a flex container, so each pair's button is a flex item (vapors lays
   out no inline-block in block flow) */
.pairs { display: flex; flex-direction: column; align-items: flex-start; gap: 2px; }
</style>

<div class="pairs">
  {if shown.get()}<RootPair index={100} />{/if}
  {for k in keys.get() key=k}<RootPair index={k.get()} />{/for}
</div>
