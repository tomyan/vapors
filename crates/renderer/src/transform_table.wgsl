// The transform table (transform_table.rs, docs/plans/flat-scene-f2.md):
// each instance names its frame's entry and its row's entry in its
// batch's range, which starts at view.rows_base; a position is moved by
// the row's transform, then the frame's. Shared by the instanced
// pipelines (instanced.rs).

// The target's size, and the first entry of the batch's row range.
struct View {
    size: vec2<f32>,
    rows_base: u32,
}

@group(0) @binding(0) var<uniform> view: View;

@group(0) @binding(1) var<storage, read> transforms: array<mat4x4<f32>>;

// `pixel`, in its frame's coordinates and its row's, on the target.
fn placed(pixel: vec2<f32>, frame: u32, row: u32) -> vec2<f32> {
    let m = transforms[frame] * transforms[view.rows_base + row];
    return (m * vec4(pixel, 0.0, 1.0)).xy;
}

// The offset `placed` adds when its transform only translates (in .xy,
// with .z 1), or .z 0 when it also scales, rotates or skews. `placed`
// keeps .xy of `m * (x, y, 0, 1)`, so the transform only translates
// when its first two columns' .xy are (1, 0) and (0, 1).
fn translation_only(frame: u32, row: u32) -> vec3<f32> {
    let m = transforms[frame] * transforms[view.rows_base + row];
    let only = all(m[0].xy == vec2(1.0, 0.0)) && all(m[1].xy == vec2(0.0, 1.0));
    return select(vec3(0.0), vec3(m[3].xy, 1.0), only);
}

// A fragment's pixel in its frame's and row's coordinates: its centre on
// the target less `shift`'s offset when `shift` only translates
// (`translation_only`), else `interpolated`. Taken from the centre, it
// is the same value however the rasterised geometry is cut, so a box
// drawn over part of its rect draws the same bytes there as over all of it.
fn local_pixel(centre: vec2<f32>, shift: vec3<f32>, interpolated: vec2<f32>) -> vec2<f32> {
    return select(interpolated, centre - shift.xy, shift.z == 1.0);
}

// `on_target` (device pixels) in clip space.
fn clip_position(on_target: vec2<f32>) -> vec4<f32> {
    return vec4(on_target.x / view.size.x * 2.0 - 1.0, 1.0 - on_target.y / view.size.y * 2.0, 0.0, 1.0);
}
