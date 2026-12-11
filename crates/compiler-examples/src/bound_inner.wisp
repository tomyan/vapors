<script>
// An element below the component's root bound by `bind:this`: the
// elements test bind_this_attached.rs checks it is in the document when
// the signal is set.
#[prop]
let inner: Signal<Option<NodeId>> = Signal::new(None);
</script>

<div class="outer"><span bind:this={inner}>x</span></div>
