// Boxes: each instance is a rectangle in device pixels with a
// background, solid borders (a width and colour per side) and circular
// corner radii. Coverage comes from the signed distance to the rounded
// outer edge, so an edge on a whole pixel is exact and a curve is
// anti-aliased over one pixel. The background fills the whole box under
// the border (background-clip: border-box). Output is non-premultiplied
// sRGB, blended by the pipeline.

struct Instance {
    @location(0) rect: vec4<f32>,          // left, top, right, bottom
    @location(1) background: vec4<f32>,
    @location(2) border: vec4<f32>,        // top, right, bottom, left
    @location(3) top_color: vec4<f32>,
    @location(4) right_color: vec4<f32>,
    @location(5) bottom_color: vec4<f32>,
    @location(6) left_color: vec4<f32>,
    @location(7) radii: vec4<f32>,         // top-left, top-right, bottom-right, bottom-left
    @location(8) row: u32,                 // the row's index in its batch's range
    @location(9) frame: u32,               // the frame's entry in the transform table
    @location(10) clip: u32,               // the innermost clip's entry in the clip table
}

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) pixel: vec2<f32>,
    @location(1) @interpolate(flat) rect: vec4<f32>,
    @location(2) @interpolate(flat) background: vec4<f32>,
    @location(3) @interpolate(flat) border: vec4<f32>,
    @location(4) @interpolate(flat) top_color: vec4<f32>,
    @location(5) @interpolate(flat) right_color: vec4<f32>,
    @location(6) @interpolate(flat) bottom_color: vec4<f32>,
    @location(7) @interpolate(flat) left_color: vec4<f32>,
    @location(8) @interpolate(flat) radii: vec4<f32>,
    @location(9) @interpolate(flat) clip: u32,
    @location(10) @interpolate(flat) row: u32,
    // where its clips cover a pixel exactly (clip.wgsl `exact_clip_rect`)
    @location(11) @interpolate(flat) exact: vec4<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, instance: Instance) -> Out {
    var corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0),
    );
    let pixel = mix(instance.rect.xy, instance.rect.zw, corners[vertex]);
    var out: Out;
    out.position = clip_position(placed(pixel, instance.frame, instance.row));
    out.pixel = pixel;
    out.rect = instance.rect;
    out.background = instance.background;
    out.border = instance.border;
    out.top_color = instance.top_color;
    out.right_color = instance.right_color;
    out.bottom_color = instance.bottom_color;
    out.left_color = instance.left_color;
    out.radii = instance.radii;
    out.clip = instance.clip;
    out.row = instance.row;
    out.exact = exact_clip_rect(instance.clip, instance.row, view.rows_base);
    return out;
}

// The side whose border `p` is in: the edge it is nearest to, measured
// in units of that side's width, which splits each corner on the line
// from the outer to the inner corner, as CSS does.
fn border_color(in: Out) -> vec4<f32> {
    let p = in.pixel;
    let w = max(in.border, vec4(0.0001));
    let top = (p.y - in.rect.y) / w.x;
    let right = (in.rect.z - p.x) / w.y;
    let bottom = (in.rect.w - p.y) / w.z;
    let left = (p.x - in.rect.x) / w.w;
    var best = in.top_color;
    var nearest = select(1e9, top, in.border.x > 0.0);
    if (in.border.y > 0.0 && right < nearest) { nearest = right; best = in.right_color; }
    if (in.border.z > 0.0 && bottom < nearest) { nearest = bottom; best = in.bottom_color; }
    if (in.border.w > 0.0 && left < nearest) { best = in.left_color; }
    return best;
}

// Signed distance from `p` to the border's inner edge, positive in the
// border: `rounded_distance` to `inner`, except that a side with no
// border has no inner edge, and neither has a corner between two such
// sides. CSS draws no border colour on a side without a border; with
// that edge, a box bordered on some sides drew a faint line in its
// border colour within half a pixel inside each unbordered edge that
// fell off pixel centres. With every side bordered this is
// `rounded_distance` exactly. A rounded corner has both of its sides
// bordered alike or neither: the element tree refuses one where a
// border meets none (`decoration.rs`), so keeping an arc when either
// side is bordered is keeping it when both are.
fn inner_edge_distance(p: vec2<f32>, inner: vec4<f32>, radii: vec4<f32>, border: vec4<f32>) -> f32 {
    let bordered = border > vec4(0.0); // top, right, bottom, left
    let sides = vec4(inner.y - p.y, p.x - inner.z, p.y - inner.w, inner.x - p.x);
    let edges = select(vec4(-1e9), sides, bordered);
    var d = max(max(edges.x, edges.y), max(edges.z, edges.w));
    if (bordered.x || bordered.w) {
        d = max(d, corner_term(p, inner.xy, vec2(1.0, 1.0), radii.x));
    }
    if (bordered.x || bordered.y) {
        d = max(d, corner_term(p, vec2(inner.z, inner.y), vec2(-1.0, 1.0), radii.y));
    }
    if (bordered.z || bordered.y) {
        d = max(d, corner_term(p, inner.zw, vec2(-1.0, -1.0), radii.z));
    }
    if (bordered.z || bordered.w) {
        d = max(d, corner_term(p, vec2(inner.x, inner.w), vec2(1.0, -1.0), radii.w));
    }
    return d;
}

@fragment
fn fs_main(in: Out) -> @location(0) vec4<f32> {
    let widest = max(max(in.border.x, in.border.y), max(in.border.z, in.border.w));
    // A box with no border has no inner edge and no border colour to
    // find (`straight/quads.wgsl` is the form that takes every step for
    // every fragment, which the tests hold this to).
    var edge = vec4(0.0);
    var m = 0.0;
    if (widest > 0.0) {
        let inner_rect = in.rect + vec4(in.border.w, in.border.x, -in.border.y, -in.border.z);
        // Each inner corner is its outer radius less the borders that meet
        // there; the element tree refuses a rounded corner whose two widths
        // differ (that inner corner would be an ellipse), so they are equal.
        let meeting = vec4(
            max(in.border.x, in.border.w),
            max(in.border.x, in.border.y),
            max(in.border.z, in.border.y),
            max(in.border.z, in.border.w),
        );
        let inner_radii = max(in.radii - meeting, vec4(0.0));
        m = clamp(0.5 + inner_edge_distance(in.pixel, inner_rect, inner_radii, in.border), 0.0, 1.0);
        edge = border_color(in);
    }
    // Mix premultiplied, so a border over a transparent background has
    // no dark fringe.
    let a = mix(in.background.a, edge.a, m);
    let rgb = mix(in.background.rgb * in.background.a, edge.rgb * edge.a, m) / max(a, 0.0001);
    // A fragment with no alpha blends nothing, whatever its coverage and
    // its clips: a transparent box with a border on one side is this on
    // every pixel but the border's.
    if (a <= 0.0) {
        return vec4(rgb, 0.0);
    }
    let outer = clamp(0.5 - rounded_distance(in.pixel, in.rect, in.radii), 0.0, 1.0);
    // Where its clips cover the pixel exactly the walk's product is 1
    // (`exact_clip_rect`).
    var clipped = 1.0;
    if (!in_exact(in.position.xy, in.exact)) {
        clipped = clip_coverage(in.position.xy, in.clip, in.row, view.rows_base);
    }
    return vec4(rgb, a * outer * clipped);
}
