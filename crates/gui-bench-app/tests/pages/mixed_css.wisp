<script>
// mixed_s4_d3.wisp with a class toggled on the row and cell rules that
// read the row's class, its hover and the previous cell, so each cell's
// style depends on nodes outside it (src/tests/mixed_css_work.rs).
use crate::tests::mixed_controls::MixedControls;
#[prop] let index: usize = 0;
#[prop] let controls: MixedControls;
let (k1, v1) = (format!("k1-{index}"), format!("v{}", index * 7));
let (k2, v2) = (format!("k2-{index}"), format!("v{}", index * 8));
let (k3, v3) = (format!("k3-{index}"), format!("v{}", index * 9));
let shown: Signal<bool> = controls.shown;
let label: Signal<String> = controls.label;
let presses: Signal<u32> = controls.presses;
let ticked: Signal<bool> = controls.ticked;
let on = index % 2 == 0;
</script>

<style>
.row { display: flex; align-items: center; gap: 8px; height: 30px; }
.cell { display: flex; gap: 4px; padding: 2px 6px; background-color: #eef2ff; }
.row:hover { background-color: #f5f5ff; }
.k { color: #6b7280; }
.act { height: 24px; }
.count { color: #4f46e5; }
.row.on .cell { background-color: #e0f2fe; }
.row:hover .k { color: #111827; }
.cell + .cell .k { font-weight: 600; }
</style>

<div class="row" class:on={on}>
  <div class="cell c1"><span class="k">{k1}</span><span class="v">{v1}</span></div>
  <div class="cell c2"><span class="k">{k2}</span><span class="v">{v2}</span></div>
  <div class="cell c3"><span class="k">{k3}</span><span class="v">{v3}</span></div>
  <div class="cell c4"><span class="k">k4</span><span class="v">fixed</span></div>
  {if shown.get()}<button class="act" onclick={move |_| presses.update(|n| *n += 1)}>{label}</button>{/if}<input class="tick" type="checkbox" bind:checked={ticked}><span class="count">{presses}</span>
</div>
