<script>
// Keyed rows, each with a handler, a class directive and a nested keyed
// list: the elements test detached_build.rs mounts it as generated (each
// builder's root placed once whole) and in the old order (each root
// placed at its creation) and compares the two documents node for node.
// The link has no text and no box of its own to reach the a11y mirror by.
#[prop]
let rows: Signal<Vec<(u32, Vec<u32>)>> = Signal::new(Vec::new());
let picked: Signal<u32> = Signal::new(0);
</script>

<style>
.list { display: flex; flex-direction: column; width: 200px; }
.row { display: flex; height: 20px; }
.row + .row { margin-top: 2px; }
.row:last-child { height: 24px; }
.name { width: 60px; }
.picked .name { color: red; }
.subs { display: flex; }
.sub { width: 10px; }
.sub:first-child { width: 14px; }
.sub + .sub { margin-left: 2px; }
</style>

<div class="list">{for row in rows.get() key=row.0}<div class="row" class:picked={picked.get() == row.get().0}><span class="name" onclick={move || picked.set(row.get().0)}>{row.get().0.to_string()}</span><a class="open" href="#row" aria-label="open"></a><div class="subs">{for sub in row.get().1 key=sub}<span class="sub">{sub.get().to_string()}</span>{/for}</div></div>{/for}</div>
