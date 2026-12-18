//! What `fast_paths_tests.rs` draws: boxes of each kind the quad shader's
//! fast paths tell apart, transparent boxes bordered on some sides (whose
//! inner edge leaves out the others) and on one side (drawn as its band),
//! boxes on those paths' edges and the clip walk's, and three shadows.

use vapors_scene::{Color, Quad, Rect, Shadow};

pub(crate) fn colour([red, green, blue, alpha]: [u8; 4]) -> Color {
    Color::from_rgba8(red, green, blue, alpha)
}

/// A box filling `rect` (left, top, right, bottom) with `rgba`.
fn filled(rect: [f32; 4], rgba: [u8; 4]) -> Quad {
    Quad::fill(Rect::new(rect[0], rect[1], rect[2], rect[3]), colour(rgba))
}

/// Boxes of each kind the fast paths tell apart, on fractional edges.
pub(crate) fn quads() -> Vec<Quad> {
    let none = Color::from_rgba8(0, 0, 0, 0);
    let mut quads = vec![
        // opaque, no border, square corners
        filled([2.25, 2.5, 30.0, 14.0], [200, 30, 30, 255]),
        // opaque, no border, each corner its own radius, one of them none
        Quad {
            radii: [6.0, 0.0, 3.5, 10.0],
            ..filled([33.5, 3.0, 61.0, 20.0], [30, 200, 30, 255])
        },
        // transparent, four borders of their own widths and colours, rounded
        Quad {
            border: [1.0, 2.0, 3.0, 4.0],
            border_colors: [
                colour([255, 0, 0, 255]),
                colour([0, 255, 0, 255]),
                colour([0, 0, 255, 255]),
                colour([255, 255, 255, 200]),
            ],
            radii: [5.0; 4],
            ..filled([4.5, 33.0, 28.25, 60.0], [0, 0, 0, 0])
        },
        // translucent fill under a translucent border
        Quad {
            border: [2.0; 4],
            border_colors: [colour([250, 120, 0, 128]); 4],
            radii: [8.0, 2.0, 8.0, 2.0],
            ..filled([31.0, 34.5, 62.0, 61.0], [10, 20, 200, 128])
        },
        // nothing to see: a transparent fill and transparent borders
        Quad {
            border: [3.0; 4],
            border_colors: [none; 4],
            ..filled([20.0, 8.0, 44.0, 50.0], [0, 0, 0, 0])
        },
        // opaque with one translucent border, over the others
        Quad {
            border: [0.0, 0.0, 0.0, 4.0],
            border_colors: [none, none, none, colour([0, 0, 0, 64])],
            radii: [0.0, 3.0, 0.0, 0.0],
            ..filled([10.0, 26.0, 54.0, 40.0], [250, 250, 250, 255])
        },
    ];
    quads.extend(partly_bordered_quads());
    quads.extend(border_only_quads());
    quads.extend(edge_quads());
    quads.extend(clip_quads());
    quads
}

/// Transparent boxes bordered on some sides only, whose inner edge leaves
/// out the unbordered sides (`quads.wgsl` `inner_edge_distance`).
fn partly_bordered_quads() -> Vec<Quad> {
    let none = Color::from_rgba8(0, 0, 0, 0);
    vec![
        // a row: transparent, a 1 px rule under it
        Quad {
            border: [0.0, 0.0, 1.0, 0.0],
            border_colors: [none, none, colour([243, 244, 246, 255]), none],
            ..filled([0.0, 22.0, 64.0, 31.0], [0, 0, 0, 0])
        },
        // transparent, top and left bordered alike, rounded between them and between the
        // unbordered sides: the inner edge leaves out the unbordered sides and their arc
        Quad {
            border: [1.5, 0.0, 0.0, 1.5],
            border_colors: [
                colour([255, 90, 90, 255]),
                none,
                none,
                colour([255, 90, 90, 255]),
            ],
            radii: [6.0, 0.0, 5.0, 0.0],
            ..filled([36.25, 6.5, 60.5, 30.75], [0, 0, 0, 0])
        },
    ]
}

/// Transparent boxes with one bordered side, which the quad shader
/// rasterises as that side's band (`quads.wgsl` `drawn_rect`): each side,
/// whole, half and fractional widths and edges, opaque and translucent.
fn border_only_quads() -> Vec<Quad> {
    let one_side = |rect: [f32; 4], side: usize, width: f32, rgba: [u8; 4]| {
        let mut border = [0.0; 4];
        border[side] = width;
        let none = Color::from_rgba8(0, 0, 0, 0);
        let mut border_colors = [none; 4];
        border_colors[side] = colour(rgba);
        Quad {
            border,
            border_colors,
            ..filled(rect, [0, 0, 0, 0])
        }
    };
    vec![
        one_side([3.25, 4.5, 59.75, 17.25], 0, 2.0, [255, 200, 0, 255]),
        one_side([30.5, 2.0, 61.25, 46.75], 1, 0.5, [0, 120, 255, 255]),
        one_side([1.75, 40.25, 50.5, 62.6], 2, 1.0, [80, 255, 80, 140]),
        one_side([6.4, 12.0, 25.0, 58.3], 3, 3.0, [255, 255, 255, 220]),
    ]
}

/// Boxes on the fast paths' edges: the narrowest border, the smallest
/// radius, and corner squares that end on pixel centres.
fn edge_quads() -> Vec<Quad> {
    vec![
        // a border half a pixel wide
        Quad {
            border: [0.5; 4],
            border_colors: [colour([255, 255, 0, 255]); 4],
            ..filled([46.0, 22.0, 62.0, 32.0], [0, 0, 0, 0])
        },
        // a radius of a thousandth of a pixel: a corner, though nothing shows it
        Quad {
            radii: [0.001; 4],
            ..filled([2.0, 16.0, 12.0, 21.0], [120, 0, 200, 255])
        },
        // corner squares whose inner edges lie on pixel centres (10 + 4.5, 44 + 4.5)
        Quad {
            radii: [4.5; 4],
            ..filled([10.0, 44.0, 26.0, 60.0], [0, 180, 180, 255])
        },
    ]
}

/// Boxes on the clip walk's edge when kept under `fast_paths_tests.rs`'s
/// clips: one far inside both, whose every pixel skips the walk
/// (clip.wgsl `exact_clip_rect`), and one inside the outer clip's
/// rectangle but over its 12 px rounded corner, whose corner pixels must
/// not. Items 10 and 11: rows 0 and 1.
fn clip_quads() -> Vec<Quad> {
    vec![
        // far inside both clips, translucent, bordered and rounded
        Quad {
            border: [2.0; 4],
            border_colors: [colour([20, 20, 160, 200]); 4],
            radii: [3.0; 4],
            ..filled([20.0, 18.0, 44.0, 44.0], [200, 200, 20, 160])
        },
        // inside the outer clip's rectangle, across its rounded corner
        filled([6.0, 5.0, 16.0, 15.0], [255, 120, 0, 255]),
    ]
}

/// A blurred and a sharp shadow, rounded, each under its caster's edge,
/// and a sharp one far inside the clips when kept.
pub(crate) fn shadows() -> Vec<Shadow> {
    let shadow = |at: [f32; 2], blur: f32, radii: [f32; 4]| {
        let caster = Rect::new(at[0], at[1], at[0] + 24.5, at[1] + 20.0);
        Shadow {
            rect: caster.offset([1.5, 2.0]),
            radii,
            blur,
            color: colour([0, 0, 0, 200]),
            caster,
            caster_radii: radii,
        }
    };
    vec![
        shadow([4.25, 5.0], 6.0, [6.0, 0.0, 6.0, 3.0]),
        shadow([34.0, 36.5], 0.0, [0.0, 8.0, 2.0, 0.0]),
        // sharp, far inside both clips when kept (row 0): skips the walk
        shadow([18.5, 18.0], 0.0, [3.0; 4]),
    ]
}
