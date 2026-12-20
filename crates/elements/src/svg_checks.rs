//! What an inline `<svg>` icon refuses (docs/icons.md, The subset),
//! before layout, naming the element, the attribute and the fix: on an
//! `svg`, attributes outside the subset, its `viewBox`, `width` and
//! `height`, how it is named to the a11y tree, and children other than
//! shapes (`path`, `rect`, `circle`) and whitespace; on a `path`,
//! `svg_path_checks`; on a `rect` or `circle`, `svg_basic_shape_checks`;
//! CSS on any, `svg_style_checks`.

use crate::attributes::Attributes;

use vapors_dom::{NodeId, SCOPE_ATTRIBUTE};

use crate::arena::Arena;
use crate::check::describe;
use crate::error::ElementError;
use crate::node::Kind;
use std::cell::RefCell;

use crate::document_shapes::DocumentShapes;

use crate::style::UsedMap;
use crate::svg::{NAMESPACE, SHAPE_TAGS, positive, view_box};

/// The attributes an `svg` takes; `fill`, `stroke` and `stroke-width`
/// are presentation attributes its paths inherit.
const ATTRIBUTES: [&str; 12] = [
    "viewBox",
    "width",
    "height",
    "aria-hidden",
    "role",
    "aria-label",
    "id",
    "class",
    "xmlns",
    "fill",
    "stroke",
    "stroke-width",
];

/// The refusals of every `svg` and `path` among `nodes`. An svg's
/// shapes are checked after layout (`svg_shape_checks`), for the svgs
/// [`mark_shapes`] marks.
pub(crate) fn refusals(
    arena: &Arena,
    nodes: &[NodeId],
    used: &UsedMap,
    scale: f32,
) -> Vec<ElementError> {
    nodes
        .iter()
        .flat_map(|&node| {
            let reasons = reasons(arena, node, used, scale);
            let element = crate::check::described_if_any(arena, node, &reasons);
            reasons.into_iter().map(move |reason| {
                ElementError::UnsupportedAttribute(format!("{element}: {reason}"))
            })
        })
        .collect()
}

/// Marks each of `svgs`, those [`svgs_of`] the rechecked nodes, to have
/// its shapes checked after layout, so a change to a path alone (its
/// `d`, its paint) rechecks its svg's shapes (#381 review, H1). Called
/// on the update's rechecked nodes only, never by the debug walk over
/// the tree, so debug and release mark alike.
pub(crate) fn mark_shapes(
    arena: &Arena,
    svgs: &[NodeId],
    used: &UsedMap,
    shapes: &RefCell<DocumentShapes>,
) {
    for &svg in svgs {
        crate::svg_shape_checks::mark((arena, used), svg, shapes);
    }
}

/// Each svg among `nodes` or holding a path among them, once, in order:
/// an svg's own checks read its shapes' paint, which decides whether it
/// is an icon, held to a size (`svg_route`, `svg_limit`).
pub(crate) fn svgs_of(arena: &Arena, nodes: &[NodeId]) -> Vec<NodeId> {
    let mut svgs: Vec<NodeId> = Vec::new();
    for &node in nodes {
        let svg = if crate::svg::is_shape(arena, node) {
            arena.get(node, "svg_checks").parent
        } else {
            Some(node)
        };
        if let Some(svg) =
            svg.filter(|&svg| crate::svg::is(arena, svg, "svg") && !svgs.contains(&svg))
        {
            svgs.push(svg);
        }
    }
    svgs
}

fn reasons(arena: &Arena, node: NodeId, used: &UsedMap, scale: f32) -> Vec<String> {
    let Some(element) = arena.get(node, "svg_checks").element() else {
        return Vec::new();
    };
    let mut found = match &*element.tag {
        "svg" => svg_reasons(arena, (node, used), &element.attributes, scale),
        "path" => crate::svg_path_checks::reasons(arena, node, &element.attributes),
        tag @ ("rect" | "circle") => {
            crate::svg_basic_shape_checks::reasons(arena, node, tag, &element.attributes)
        }
        _ => return Vec::new(),
    };
    found.extend(crate::svg_style_checks::reasons(arena, node, used));
    found
}

fn svg_reasons(
    arena: &Arena,
    (node, used): (NodeId, &UsedMap),
    attributes: &Attributes,
    scale: f32,
) -> Vec<String> {
    let mut found = outside(attributes, &ATTRIBUTES, "<svg>");
    found.extend(sizes(attributes));
    // the atlas's cap is the icon route's; shapes have none, and an svg
    // of no known route has CSS refused, and is checked again when that
    // changes
    if crate::svg_route::route(arena, used, node) == Some(crate::svg_route::Route::Icon) {
        found.extend(crate::svg_limit::reason(attributes, scale));
    }
    found.extend(named(attributes));
    found.extend(namespace(attributes));
    found.extend(children(arena, node));
    found
}

/// Each of `attributes` not in `allowed`, which `tag` does not take.
/// The compiler's scoping attribute is always accepted: a component with
/// a `<style>` tags every element with it, and it is not painted or
/// exposed to the a11y tree.
pub(crate) fn outside(attributes: &Attributes, allowed: &[&str], tag: &str) -> Vec<String> {
    attributes
        .keys()
        .filter(|name| !allowed.contains(name) && *name != SCOPE_ATTRIBUTE)
        .map(|name| format!("its {name} attribute is not in the icon subset (docs/icons.md), which takes {} on an {tag}; remove it", allowed.join(", ")))
        .collect()
}

/// The `viewBox`, `width` and `height`, and that the two agree.
fn sizes(attributes: &Attributes) -> Vec<String> {
    let view = attributes.get("viewBox").map(|text| (text, view_box(text)));
    let mut found: Vec<String> = view_box_reason(view).into_iter().collect();
    let size = ["width", "height"].map(|name| size(attributes, name));
    found.extend(size.iter().filter_map(|size| size.as_ref().err().cloned()));
    if let (Some((_, Some([.., vw, vh]))), [Ok(w), Ok(h)]) = (view, size) {
        found.extend(ratio([w, h], [vw, vh]));
    }
    found
}

/// Why the `viewBox` (its text and numbers, when given) is refused.
fn view_box_reason(view: Option<(&str, Option<[f32; 4]>)>) -> Option<String> {
    match view {
        None => Some("its viewBox attribute is required: four numbers, min-x min-y width height, such as viewBox=\"0 0 16 16\"".to_owned()),
        Some((text, None)) => Some(format!("its viewBox {text:?} is not four numbers (min-x min-y width height, separated by spaces or one comma); write it as viewBox=\"0 0 16 16\"")),
        Some((text, Some([.., w, h]))) if w <= 0.0 || h <= 0.0 => Some(format!("its viewBox {text:?} has a width or height not above 0, which draws nothing; give both above 0")),
        Some(_) => None,
    }
}

fn size(attributes: &Attributes, name: &str) -> Result<f32, String> {
    let Some(text) = attributes.get(name) else {
        return Err(format!(
            "its {name} attribute is required: the icon's {name} in CSS px, such as {name}=\"16\""
        ));
    };
    positive(text).ok_or(format!("its {name} {text:?} is not a positive number with no unit; give CSS px as a bare number, such as {name}=\"16\""))
}

/// A refusal when `[w, h]` is not in the ratio of the view box's
/// `[vw, vh]` (to a part in 10^5, f32's rounding of the four numbers).
fn ratio([w, h]: [f32; 2], [vw, vh]: [f32; 2]) -> Option<String> {
    let (a, b) = (w * vh, h * vw);
    if vw <= 0.0 || vh <= 0.0 || (a - b).abs() <= 1e-5 * a.max(b) {
        return None;
    }
    Some(format!(
        "its width and height ({w} x {h}) are not in the ratio of its viewBox ({vw} x {vh}); preserveAspectRatio is not built, so give a width and height in the viewBox's ratio"
    ))
}

/// How the icon is named to the a11y tree: decorative or a named image.
fn named(attributes: &Attributes) -> Option<String> {
    let get = |name| attributes.get(name);
    if get("aria-hidden") == Some("true") {
        return None;
    }
    if get("role") != Some("img") {
        return Some("needs aria-hidden=\"true\" (a decorative icon, left out of the a11y tree) or role=\"img\" with an aria-label (a named image); give one of the two".to_owned());
    }
    let label = get("aria-label").map(str::trim).unwrap_or_default();
    label.is_empty().then(|| "has role=\"img\" and no aria-label; name it with a non-empty aria-label, or mark it decorative with aria-hidden=\"true\"".to_owned())
}

fn namespace(attributes: &Attributes) -> Option<String> {
    let xmlns = attributes
        .get("xmlns")
        .filter(|value| *value != NAMESPACE)?;
    Some(format!(
        "its xmlns {xmlns:?} is not the SVG namespace; remove it or write xmlns=\"{NAMESPACE}\""
    ))
}

/// Children other than shapes and whitespace, and no shape at all.
fn children(arena: &Arena, node: NodeId) -> Vec<String> {
    let kids = arena.children(node);
    let mut found: Vec<String> = kids
        .iter()
        .filter_map(|&child| child_reason(arena, child))
        .collect();
    if !kids.iter().any(|&child| crate::svg::is_shape(arena, child)) {
        found.push(
            "holds no <path>, <rect> or <circle>, so it draws nothing; add one or remove the svg"
                .to_owned(),
        );
    }
    found
}

/// Why `child` of an svg is refused: anything but a shape or whitespace.
fn child_reason(arena: &Arena, child: NodeId) -> Option<String> {
    match &arena.get(child, "svg_checks").kind {
        Kind::Text(text) if text.trim().is_empty() => None,
        Kind::Text(text) => Some(format!(
            "holds the text {text:?}, and an svg holds <path>, <rect> and <circle> elements and whitespace only; remove the text, or name the icon with aria-label"
        )),
        Kind::Element(element) if SHAPE_TAGS.contains(&&*element.tag) => None,
        Kind::Element(_) => Some(format!(
            "holds {}, and an svg holds <path>, <rect> and <circle> elements and whitespace only; move it out of the svg",
            describe(arena, child)
        )),
    }
}
