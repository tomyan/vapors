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
//! - An expression, or the script, naming `dom`: the generated code's
//!   Dom handle, which binding refuses (`names.rs`) but reading does not.
//!   A name that cannot be read as tokens counts as naming it.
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
    !script.iter().any(|statement| names_dom(statement))
        && !attributes_name_dom(element)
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
                || attributes_name_dom(element)
                || element.children.iter().any(sees_nodes)
        }
        Node::Component(_) | Node::Render(_) => true,
        Node::Text(text) => text.parts.iter().any(|part| match part {
            Part::Expr(expr) => names_dom(&expr.code),
            Part::Literal(_) => false,
        }),
        Node::If(block) => {
            names_dom(&block.condition.code)
                || block.then.iter().any(sees_nodes)
                || block.otherwise.iter().flatten().any(sees_nodes)
        }
        Node::For(block) => {
            names_dom(&block.iterable.code)
                || block.key.as_ref().is_some_and(|key| names_dom(&key.code))
                || block.children.iter().any(sees_nodes)
        }
        Node::Snippet(snippet) => snippet.children.iter().any(sees_nodes),
    }
}

fn attributes_name_dom(element: &Element) -> bool {
    element
        .attributes
        .iter()
        .any(|attribute| match &attribute.value {
            AttrValue::Expr(expr) => names_dom(&expr.code),
            AttrValue::Literal(_) => false,
        })
}

/// Whether `code` names `dom`; code that is not tokens counts as naming it.
fn names_dom(code: &str) -> bool {
    TokenStream::from_str(code).map_or(true, tokens_name_dom)
}

fn tokens_name_dom(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => ident == "dom",
        TokenTree::Group(group) => tokens_name_dom(group.stream()),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    })
}
