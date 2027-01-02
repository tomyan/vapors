<script>
// Two roots: a cell holding an element, which mounts compact as a root
// of the component, beside a button with a listener, which keeps the
// component from being instanceable as a whole (src/tests/root_pair*.rs).
#[prop] let index: usize = 0;
let label = format!("cell {index}");
let presses: Signal<u32> = Signal::new(0);
</script>

<style>
.a { display: flex; gap: 4px; height: 20px; background-color: #eef2ff; }
.go { height: 20px; }
</style>

<div class="a"><span class="k">{label}</span><span class="v">fixed</span></div>
<button class="go" onclick={move |_| presses.update(|n| *n += 1)}>x</button>
