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
//! - An expression, or the script, naming a name the generated code
//!   binds: one of `names::RESERVED` (`dom`, the Dom; `parent` and
//!   `before`, where a builder places, a detached element inside a
//!   nested block; `roots`; ...) or one the emitter made for this
//!   component (its node locals such as `div0`, anchors, props locals,
//!   snippets: `Emitter::generated`, as found by an earlier pass at the
//!   same width; see `passes.rs`), also when written raw (`r#dom`).
//!   Binding these is refused (`names.rs`); reading them is not. Code
//!   that cannot be read as
//!   tokens counts as naming one, and so does any code when the names
//!   are not known (a counting pass). A script with a `#[dispatcher]`
//!   names `dom` (its generated `Dispatcher::new(dom.dyn_dom(), ..)`),
//!   so its component keeps the old order.
//!
//! Only the component's own code is judged: a closure, a Dom handle or
//! a node passed in as a prop, or an effect of the host's on a prop
//! signal, is not. The host's code cannot see this component's nodes
//! but through a `bind:this` or a prop, and a prop's value is opaque
//! here; a rule across components would retire this. Nor is code that
//! reaches a name without spelling it as a token: `include!`, a
//! procedural macro whose output names `dom` with call-site hygiene,
//! an argument a rendering component passes to a snippet, or a name
//! captured in a format string (`{div0:?}`, which gives an id, as `Dom`
//! is not `Debug`). Reading these would take expanding the code; none
//! is in the repository's components.
//!
//! The names are those the emitter reserves; a mounted component's
//! unread binding (`_{var}`, `component_tag.rs`) is not among them, and
//! needs not be, as a component tag keeps every root above it in the
//! old order.
//!
//! What cannot, from the generated code: creating, attributes, class
//! directives, style bindings, text and properties write to the node
//! they act on; `on<event>` and `bind:<property>` add listeners, and no
//! Dom call dispatches an event during a build; `{if}` and `{for}` build
//! the same constructs, and are judged by their bodies. Tags are static
//! (there is no dynamic tag or attribute spread), and `autofocus` is
//! refused (`attribute_refusals.rs`), so nothing focuses during a build.

use std::str::FromStr;

use std::collections::HashSet;

use proc_macro2::{TokenStream, TokenTree};

use super::attribute_kind::{AttributeKind, kind};
use crate::ast::{AttrValue, Element, Node, Part};

/// Whether the builder root `element` may be built detached, in a
/// component whose script's statements are `script` and whose generated
/// code binds `generated` (`None`: not known, so no root is).
pub(crate) fn may_build_detached(
    element: &Element,
    script: &[String],
    generated: Option<&HashSet<String>>,
) -> bool {
    let Some(generated) = generated else {
        return false;
    };
    let rule = Rule { generated };
    !script
        .iter()
        .any(|statement| rule.names_node_handle(statement))
        && !rule.attributes_name_node_handle(element)
        && !element.children.iter().any(|node| rule.sees_nodes(node))
}

/// The rule for one component: the names its generated code binds.
struct Rule<'a> {
    generated: &'a HashSet<String>,
}

impl Rule<'_> {
    /// Whether building `node` can see a node, as the module says.
    fn sees_nodes(&self, node: &Node) -> bool {
        match node {
            Node::Element(element) => {
                element
                    .attributes
                    .iter()
                    .any(|a| kind(a) == AttributeKind::BindThis)
                    || self.attributes_name_node_handle(element)
                    || element.children.iter().any(|node| self.sees_nodes(node))
            }
            Node::Component(_) | Node::Render(_) => true,
            Node::Text(text) => text.parts.iter().any(|part| match part {
                Part::Expr(expr) => self.names_node_handle(&expr.code),
                Part::Literal(_) => false,
            }),
            Node::If(block) => {
                self.names_node_handle(&block.condition.code)
                    || block.then.iter().any(|node| self.sees_nodes(node))
                    || block
                        .otherwise
                        .iter()
                        .flatten()
                        .any(|node| self.sees_nodes(node))
            }
            Node::For(block) => {
                self.names_node_handle(&block.iterable.code)
                    || block
                        .key
                        .as_ref()
                        .is_some_and(|key| self.names_node_handle(&key.code))
                    || block.children.iter().any(|node| self.sees_nodes(node))
            }
            Node::Snippet(snippet) => snippet.children.iter().any(|node| self.sees_nodes(node)),
        }
    }

    fn attributes_name_node_handle(&self, element: &Element) -> bool {
        element
            .attributes
            .iter()
            .any(|attribute| match &attribute.value {
                AttrValue::Expr(expr) => self.names_node_handle(&expr.code),
                AttrValue::Literal(_) => false,
            })
    }

    /// Whether `code` names a name the generated code binds, as the module
    /// says; code that is not tokens counts as naming one.
    fn names_node_handle(&self, code: &str) -> bool {
        TokenStream::from_str(code).map_or(true, |tokens| self.tokens_name_node_handle(tokens))
    }

    fn tokens_name_node_handle(&self, tokens: TokenStream) -> bool {
        tokens.into_iter().any(|tree| match tree {
            TokenTree::Ident(ident) => {
                // `r#dom` reads `dom`: proc_macro2 prints the prefix
                let name = ident.to_string();
                let name = name.strip_prefix("r#").unwrap_or(&name);
                super::names::is_reserved(name) || self.generated.contains(name)
            }
            TokenTree::Group(group) => self.tokens_name_node_handle(group.stream()),
            TokenTree::Punct(_) | TokenTree::Literal(_) => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::Rule;

    #[test]
    fn code_that_is_not_tokens_counts_as_naming_a_node_handle() {
        let generated = HashSet::from(["div0".to_owned()]);
        let rule = Rule {
            generated: &generated,
        };
        assert!(rule.names_node_handle("\"unterminated"));
        assert!(rule.names_node_handle("note(div0)"));
        assert!(!rule.names_node_handle("shown.get() + i32::MAX"));
    }
}
