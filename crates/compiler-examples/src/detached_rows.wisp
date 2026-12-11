<script>
// Keyed rows, each with a handler, a class directive and a nested keyed
// list: the elements test detached_build.rs mounts it as generated (each
// builder's root placed once whole) and in the old order (each root
// placed at its creation) and compares the two documents node for node.
// The open link is a flex item, so has a box of its own; the more link
// sits in its tag's text run and has none. The a11y tree leaves out an
// element without a box today, so the more link is not in it; once it
// is, the a11y mirror check in detached_build.rs holds that a root
// built detached brings it to the mirror.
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

<div class="list">{for row in rows.get() key=row.0}<div class="row" class:picked={picked.get() == row.get().0}><span class="name" onclick={move || picked.set(row.get().0)}>{row.get().0.to_string()}</span><a class="open" href="#row" aria-label="open"></a><span class="tag">see <a class="more" href="#row">more</a></span><div class="subs">{for sub in row.get().1 key=sub}<span class="sub">{sub.get().to_string()}</span>{/for}</div></div>{/for}</div>
