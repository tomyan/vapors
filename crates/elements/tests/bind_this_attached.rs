//! `bind:this` gives an element's node while it is mounted: when the
//! signal is set at a top-level mount (no batch, so an effect reading it
//! runs at once), the node is in the document, for an element below its
//! component's root, one inside a child component and one in a snippet
//! rendered below the root.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use support::document;
use vapors_compiler_examples::bound_inner::{BoundInner, BoundInnerProps};
use vapors_compiler_examples::bound_inner_host::{BoundInnerHost, BoundInnerHostProps};
use vapors_compiler_examples::bound_render::{BoundRender, BoundRenderProps};
use vapors_dom::NodeId;
use vapors_elements::Document;
use vapors_signals::{Effect, Signal};

/// Whether `node` hangs from the document's root.
fn in_document(doc: &Document, node: NodeId) -> bool {
    let mut at = node;
    while let Some(parent) = doc.parent(at) {
        at = parent;
    }
    at == doc.root()
}

/// For each node the signal held when an effect read it: whether it was
/// in the document then.
fn seen_on_set<T>(
    mount: impl FnOnce(&Rc<RefCell<Document>>, Signal<Option<NodeId>>) -> T,
) -> Vec<bool> {
    let doc = Rc::new(RefCell::new(document()));
    let inner = Signal::new(None);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (into, reader) = (Rc::clone(&seen), Rc::clone(&doc));
    let _effect = Effect::new(move || {
        if let Some(node) = inner.get() {
            into.borrow_mut().push(in_document(&reader.borrow(), node));
        }
    });
    let _mounted = mount(&doc, inner);
    seen.take()
}

#[test]
fn an_element_below_the_root_is_in_the_document_when_bound() {
    // When
    let seen = seen_on_set(|doc, inner| {
        let body = doc.borrow().body();
        BoundInner::mount(doc, body, BoundInnerProps { inner })
    });

    // Then
    assert_eq!(seen, [true]);
}

#[test]
fn an_element_inside_a_child_component_is_in_the_document_when_bound() {
    // When
    let seen = seen_on_set(|doc, inner| {
        let body = doc.borrow().body();
        BoundInnerHost::mount(doc, body, BoundInnerHostProps { inner })
    });

    // Then
    assert_eq!(seen, [true]);
}

#[test]
fn an_element_in_a_snippet_rendered_below_the_root_is_in_the_document_when_bound() {
    // When
    let seen = seen_on_set(|doc, inner| {
        let body = doc.borrow().body();
        BoundRender::mount(doc, body, BoundRenderProps { inner })
    });

    // Then
    assert_eq!(seen, [true]);
}
