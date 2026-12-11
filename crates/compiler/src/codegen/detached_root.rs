//! Which builder roots are built detached (entry 321). A builder's root
//! is placed once it is whole only when nothing in its subtree can see a
//! node while the build runs; otherwise it is placed first, as before,
//! so the subtree is in the document as each node is made.
//!
//! What can see a node during a build, and so keeps the old order:
//! - `bind:this` below the root: the signal is set during the build, and
//!   at a top-level mount (no batch) an effect reading it runs at once.
//!   `bind:this` on the root itself is set after the root's insert.
//! - A component tag: its own code (its `bind:this`, a library
//!   component's `watch_appearance`, `watch_hits` or scene calls) runs
//!   during the build, into a parent that would be detached.
//! - `{render}`: a snippet's content is not known here.
//! - An expression, or the script, naming one of the generated code's
//!   handles on nodes: `dom` (the Dom), `parent` and `before` (where the
//!   builder places, a detached element inside a nested block), `roots`,
//!   or a name ending in a digit, as every generated node name does
//!   (`Emitter::fresh`), other than a number type such as `i32`. Binding
//!   these is refused (`names.rs`); reading them is not. Code that cannot
//!   be read as tokens counts as naming one. A script with a
//!   `#[dispatcher]` names `dom` (its generated `Dispatcher::new(
//!   dom.dyn_dom(), ..)`), so its component keeps the old order.
//!
//! Only the component's own code is judged: a closure passed in as a
//! prop, or an effect of the host's on a prop signal, is not.
//!
//! What cannot, from the generated code: creating, attributes, class
//! directives, style bindings, text and properties write to the node
//! they act on; `on<event>` and `bind:<property>` add listeners, and no
//! Dom call dispatches an event during a build; `{if}` and `{for}` build
//! the same constructs, and are judged by their bodies. Tags are static
//! (there is no dynamic tag or attribute spread), and `autofocus` is
//! refused (`attribute_refusals.rs`), so nothing focuses during a build.

use std::str::FromStr;

use proc_macro2::{TokenStream, TokenTree};

use super::attribute_kind::{AttributeKind, kind};
use crate::ast::{AttrValue, Element, Node, Part};

/// Whether the builder root `element` may be built detached, in a
/// component whose script's statements are `script`.
pub(crate) fn may_build_detached(element: &Element, script: &[String]) -> bool {
    !script.iter().any(|statement| names_node_handle(statement))
        && !attributes_name_node_handle(element)
        && !element.children.iter().any(sees_nodes)
}

/// Whether building `node` can see a node, as the module says.
fn sees_nodes(node: &Node) -> bool {
    match node {
        Node::Element(element) => {
            element
                .attributes
                .iter()
                .any(|a| kind(a) == AttributeKind::BindThis)
                || attributes_name_node_handle(element)
                || element.children.iter().any(sees_nodes)
        }
        Node::Component(_) | Node::Render(_) => true,
        Node::Text(text) => text.parts.iter().any(|part| match part {
            Part::Expr(expr) => names_node_handle(&expr.code),
            Part::Literal(_) => false,
        }),
        Node::If(block) => {
            names_node_handle(&block.condition.code)
                || block.then.iter().any(sees_nodes)
                || block.otherwise.iter().flatten().any(sees_nodes)
        }
        Node::For(block) => {
            names_node_handle(&block.iterable.code)
                || block
                    .key
                    .as_ref()
                    .is_some_and(|key| names_node_handle(&key.code))
                || block.children.iter().any(sees_nodes)
        }
        Node::Snippet(snippet) => snippet.children.iter().any(sees_nodes),
    }
}

fn attributes_name_node_handle(element: &Element) -> bool {
    element
        .attributes
        .iter()
        .any(|attribute| match &attribute.value {
            AttrValue::Expr(expr) => names_node_handle(&expr.code),
            AttrValue::Literal(_) => false,
        })
}

/// The generated code's names for the Dom and for nodes it holds.
const NODE_HANDLES: [&str; 4] = ["dom", "parent", "before", "roots"];

/// Rust's number types, the names ending in a digit no node has.
const NUMBER_TYPES: [&str; 12] = [
    "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128", "f32", "f64",
];

/// Whether `code` names a handle on nodes, as the module says; code that
/// is not tokens counts as naming one.
fn names_node_handle(code: &str) -> bool {
    TokenStream::from_str(code).map_or(true, tokens_name_node_handle)
}

fn tokens_name_node_handle(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => {
            let name = ident.to_string();
            NODE_HANDLES.contains(&name.as_str())
                || (name.ends_with(|c: char| c.is_ascii_digit())
                    && !NUMBER_TYPES.contains(&name.as_str()))
        }
        TokenTree::Group(group) => tokens_name_node_handle(group.stream()),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    })
}

#[cfg(test)]
mod tests {
    use super::names_node_handle;

    #[test]
    fn code_that_is_not_tokens_counts_as_naming_a_node_handle() {
        assert!(names_node_handle("\"unterminated"));
        assert!(!names_node_handle("shown.get()"));
    }
}
