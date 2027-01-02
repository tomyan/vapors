<script>
// A row of 4 cells holding elements and three dynamic
// children: that block, a bound checkbox and a signal's text
// (mixed compact regions, src/tests/mixed_rows*.rs). Its last cell holds
// literals alone, so its template has no hole to probe. Four holes in
// all: a whole row's template probes each hole in its condition, and
// clippy's cognitive complexity limit (12) fails a mount with six.
use crate::tests::mixed_controls::MixedControls;
#[prop] let index: usize = 0;
#[prop] let controls: MixedControls;
let (k1, v1) = (format!("k1-{index}"), format!("v{}", index * 7));
let k2 = format!("k2-{index}");
let v3 = format!("v{}", index * 9);
let shown: Signal<bool> = controls.shown;
let label: Signal<String> = controls.label;
let presses: Signal<u32> = controls.presses;
let ticked: Signal<bool> = controls.ticked;
</script>

<style>
.row { display: flex; align-items: center; gap: 8px; height: 30px; }
.cell { display: flex; gap: 4px; padding: 2px 6px; background-color: #eef2ff; }
.row:hover { background-color: #f5f5ff; }
.k { color: #6b7280; }
.act { height: 24px; }
.count { color: #4f46e5; }
</style>

<div class="row">
  <div class="cell c1"><span class="k">{k1}</span><span class="v">{v1}</span></div>
  <div class="cell c2"><span class="k">{k2}</span><span class="v">v2</span></div>
  <div class="cell c3"><span class="k">k3</span><span class="v">{v3}</span></div>
  <div class="cell c4"><span class="k">k4</span><span class="v">fixed</span></div>
  {if shown.get()}<button class="act" onclick={move |_| presses.update(|n| *n += 1)}>{label}</button>{/if}<input class="tick" type="checkbox" bind:checked={ticked}><span class="count">{presses}</span>
</div>
