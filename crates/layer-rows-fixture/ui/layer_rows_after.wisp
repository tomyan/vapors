<script>
#[prop] let marked: Signal<bool> = Signal::new(false);
let rows: Vec<usize> = (0..4).collect();
</script>

<style>
.row { position: relative; height: 24px; margin-bottom: 8px; background-color: #ffffff; }
.tag { position: absolute; left: 12px; top: 6px; width: 60px; height: 12px; background-color: #3b82f6; }
.badge { position: absolute; left: 4px; top: 4px; width: 16px; height: 16px; background-color: #ef4444; }
</style>

<div class="rows">
  {for r in rows.clone() key=r}<div class="row" data-row={r.get().to_string()}><div class="tag"></div>{if marked.get()}<div class="badge"></div>{/if}</div>{/for}
</div>
