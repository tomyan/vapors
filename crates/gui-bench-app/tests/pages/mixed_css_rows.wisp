<script>
// Keyed rows of mixed_css.wisp (src/tests/mixed_css_work.rs).
use crate::tests::mixed_controls::MixedControls;
use super::mixed_css::{MixedCss, MixedCssProps};
#[prop] let keys: Signal<Vec<usize>> = Signal::new(Vec::new());
#[prop] let controls: MixedControls;
</script>

<div class="rows">
  {for k in keys.get() key=k}<MixedCss index={k.get()} controls={controls} />{/for}
</div>
