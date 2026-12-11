<script>
// `bound_inner.wisp` inside an element of another component: its bound
// span is in the document when the signal is set (bind_this_attached.rs).
use crate::bound_inner::{BoundInner, BoundInnerProps};
#[prop]
let inner: Signal<Option<NodeId>> = Signal::new(None);
</script>

<section><BoundInner inner={inner} /></section>
