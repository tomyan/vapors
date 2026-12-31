<script>
#[prop]
let x: Signal<f32> = Signal::new(0.0);
</script>

<style>
.track { position: relative; width: 180px; height: 40px; }
.cursor { position: absolute; top: 0; width: 2px; height: 40px; background-color: #f80; }
</style>

<div class="track">
    <div class="cursor" style:left={x.get()}></div>
</div>
