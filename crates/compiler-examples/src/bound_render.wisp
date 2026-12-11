<script>
// A `bind:this` inside a snippet rendered below the component's root:
// the elements test bind_this_attached.rs checks the bound span is in
// the document when the signal is set.
#[prop]
let inner: Signal<Option<NodeId>> = Signal::new(None);
</script>

{snippet bound()}<span bind:this={inner}>x</span>{/snippet}
<div class="outer">{render bound()}</div>
