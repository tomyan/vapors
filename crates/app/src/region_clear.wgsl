// A region of the retained backing overwritten with the canvas colour
// (`region_clear.rs`): one triangle over the whole target, cut to the
// region by the pass's scissor; the pipeline writes, it does not blend.

@group(0) @binding(0) var<uniform> colour: vec4<f32>;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return colour;
}
