//! The generated code's calls, applied to the tree. A call with an id
//! the document does not hold panics naming the call (see `arena`). A
//! tag or event the tree does not implement yet is accepted here and
//! refused by `update` while it is in the document (see `check`).

use crate::dom_keyed::instance::queries::Resolved;
use vapors_dom::{
    BoundProperty, BoundValue, CompiledSheet, Dom, Handler, NodeId, PropertyValue, StyleKey,
};

use crate::document::Document;
use crate::node::{Element, Kind, Node};
use crate::style::SheetKind;

impl Dom for Document {
    fn create_element(&mut self, tag: &str) -> NodeId {
        self.arena
            .insert(Node::new(Kind::Element(Element::new(tag))))
    }

    fn create_keyed_element(&mut self, key: &'static StyleKey) -> NodeId {
        self.create_keyed_at(key, None)
    }

    fn create_fixed_text_element(&mut self, key: &'static StyleKey) -> NodeId {
        let node = self.create_keyed_element(key);
        self.arena
            .get_mut(node, "create_fixed_text_element")
            .element_mut()
            .expect("created element")
            .fixed_text_site = true;
        node
    }

    fn create_baseline_text_row(&mut self, key: &'static StyleKey) -> NodeId {
        let node = self.create_keyed_element(key);
        self.arena
            .get_mut(node, "create_baseline_text_row")
            .element_mut()
            .expect("created element")
            .baseline_row_site = true;
        node
    }

    fn hint_hover_fill(&mut self, node: NodeId) {
        self.arena
            .get(node, "hint_hover_fill")
            .element()
            .expect("hint_hover_fill: the generated code hints only elements it created");
        self.hover_fill_sites.insert(node);
    }

    fn __hint_region_root(&mut self, node: NodeId) {
        self.arena
            .get_mut(node, "__hint_region_root")
            .element_mut()
            .expect("__hint_region_root: the generated code hints only elements it created")
            .region_hint = true;
    }

    fn __instances(&self) -> bool {
        self.instances.on
    }

    fn __mount_instance(
        &mut self,
        template: &'static vapors_dom::instance::Template,
        record: vapors_dom::instance::Record,
    ) -> NodeId {
        self.mount_instance(template, record)
    }

    fn toggle_classes(&mut self, node: NodeId, toggles: &[(&str, bool)]) {
        self.make_ordinary_for(node, "toggle_classes");
        match self.toggled_class(node, toggles) {
            Ok(Some(class)) => self.write_attribute_text(node, "class", class),
            Ok(None) => {}
            Err(refusal) => self.refuse(node, format!("toggle_classes: {refusal}")),
        }
    }

    fn bind_style(&mut self, node: NodeId, property: BoundProperty, value: BoundValue) {
        self.make_ordinary_for(node, "bind_style");
        match self.bound_style(node, property, value) {
            Ok(Some(style)) => self.write_attribute_text(node, "style", style),
            Ok(None) => {}
            Err(refusal) => self.refuse(node, format!("bind_style: {refusal}")),
        }
    }

    fn style_key(&self, node: NodeId) -> Option<&'static StyleKey> {
        match self.resolve(node, "style_key") {
            Resolved::Node(found) => found.element()?.key,
            Resolved::Reserved(descendant) => descendant.key(),
        }
    }

    /// Every mount calls it; only an event not declared before can
    /// change an element's refusal, so only that checks every element.
    fn declare_events(&mut self, names: &[&str]) {
        let before = self.declared_events.len();
        self.declared_events
            .extend(names.iter().map(|name| (*name).to_owned()));
        if self.declared_events.len() > before {
            self.checks.all = true;
        }
    }

    /// Every mount calls it; a sheet already added changes nothing. A
    /// new one restyles every element: which elements its rules reach
    /// is not worked out. One whose text does not hash as the compiler
    /// said is refused (`Sheets::compiled_text`), checked once per sheet
    /// (`Sheets::add_compiled`).
    fn add_style(&mut self, sheet: CompiledSheet<'_>) {
        if self.sheets.add_compiled(SheetKind::Scope, sheet) {
            self.note_change();
            self.dirty.everything();
        }
    }

    /// As [`Dom::add_style`], unscoped.
    fn add_global_style(&mut self, sheet: CompiledSheet<'_>) {
        if self.sheets.add_compiled(SheetKind::Global, sheet) {
            self.note_change();
            self.dirty.everything();
        }
    }

    fn create_text(&mut self, text: &str) -> NodeId {
        self.arena.insert(Node::new(Kind::Text(text.to_owned())))
    }

    /// The restyle it marks covers `:invalid` following a number
    /// field's `min`, `max` or `step` (3-E3c), which
    /// `invalid_follows_a_max_narrowed_under_the_value` pins.
    /// Refused for an attribute the element's key fixes (`dom_keyed`).
    fn set_attribute(&mut self, node: NodeId, name: &str, value: &str) {
        self.make_ordinary_for(node, "set_attribute");
        if let Some(refusal) = self.style_key(node).and_then(|key| key.refusal(name)) {
            return self.refuse(node, format!("set_attribute: {refusal}"));
        }
        self.write_attribute(node, name, value);
    }

    fn set_text(&mut self, node: NodeId, text: &str) {
        self.make_ordinary_for(node, "set_text");
        self.note_change();
        if self.sheets.features.empty
            && let Some(parent) = self.parent(node)
        {
            self.dirty.subtree(parent);
        }
        match &mut self.arena.get_mut(node, "set_text").kind {
            Kind::Text(current) if current == text => {}
            Kind::Text(current) => {
                text.clone_into(current);
                self.mark_text_changed(node);
            }
            Kind::Element(element) => panic!(
                "set_text: {node:?} is a <{}> element, not a text node",
                element.tag
            ),
        }
    }

    /// `checked` restyles for `:checked` (3-E3b); `value` for a number
    /// field's `:invalid` (3-E3c).
    fn set_property(&mut self, node: NodeId, name: &str, value: PropertyValue) {
        self.note_change();
        self.element_mut(node, "set_property")
            .properties
            .insert(name.to_owned(), value);
        self.boxes.marks.mark(node);
        match name {
            "checked" => self.mark_flag(node, vapors_css::tree::States::CHECKED),
            "value" => {
                self.mark_flag(node, vapors_css::tree::States::INVALID);
                self.editor_from_text(node);
            }
            _ => {}
        }
    }

    fn append(&mut self, parent: NodeId, child: NodeId) {
        self.insert_before(parent, child, None);
    }

    /// Also marks what the move restyles: the child, and both parents'
    /// children where the sheets make siblings matter.
    fn insert_before(&mut self, parent: NodeId, child: NodeId, before: Option<NodeId>) {
        self.make_ordinary_around(parent, child, before);
        // A new node put under a parent outside the document is only placed: nothing in a
        // detached tree is styled, laid out, painted or mirrored. When its top goes into the
        // document, that insert records it as added (its subtree is gathered from it,
        // `style_checks_added.rs`), marks it and its subtree restyled, and notes it inserted,
        // so its boxes are built with their descendants.
        if self.parent(child).is_none() && !self.attached(parent) {
            self.arena.place("insert_before", parent, child, before);
            return;
        }
        self.note_replaced(child);
        let within = self.parent(child) == Some(parent);
        if let Some(old) = self.parent(child) {
            self.boxes.note_removed(&self.arena, old, child);
            self.mark_moved_out(old, child, parent);
        }
        self.arena.place("insert_before", parent, child, before);
        self.checks.added.push(child);
        self.boxes.note_inserted(parent, child);
        if within {
            self.mark_moved_within(parent, child);
        } else {
            self.mark_children_changed(parent, child, true);
        }
    }

    /// Detaches the node and frees it with its subtree: its id and its
    /// descendants' ids are stale from here on, and using one panics.
    fn remove(&mut self, node: NodeId) {
        self.make_ordinary_for(node, "remove");
        assert!(
            node != self.root() && node != self.body(),
            "remove: {node:?} is the document's <{}>, which components mount under and which is never removed",
            if node == self.root() { "html" } else { "body" }
        );
        self.note_change();
        if let Some(parent) = self.parent(node) {
            self.mark_children_changed(parent, node, false);
            self.boxes.note_removed(&self.arena, parent, node);
        }
        self.drop_focus_within(node);
        self.drop_scene_entries(node);
        self.note_freed(node);
        self.forget_subtree(node, true);
        self.arena.detach(node);
        self.arena.free_subtree(node);
        // a number or text field's editing state goes with it (3-E3c, E6a)
        self.committed
            .retain(|field, _| self.arena.contains(*field));
        self.editors.retain(|field, _| self.arena.contains(*field));
    }

    fn watch_appearance(&mut self, anchor: NodeId, sink: vapors_dom::AppearanceSink) {
        self.watch(anchor, sink);
    }

    fn watch_hits(&mut self, anchor: NodeId, surface: &str, source: vapors_dom::HitSource) {
        self.watch_scene_hits(anchor, surface, source);
    }

    fn hits_moved(&mut self, anchor: NodeId) {
        self.scene_hits_moved(anchor);
    }

    fn set_scene_transform(&mut self, anchor: NodeId, value: vapors_scene3d_model::Transform) {
        self.set_transform(anchor, value);
    }

    fn watch_scene_transform(&mut self, anchor: NodeId, sink: vapors_dom::SceneTransformSink) {
        self.watch_transform(anchor, sink);
    }

    fn listen(&mut self, node: NodeId, event: &str, handler: Handler) {
        self.make_ordinary_for(node, "listen");
        self.checks.marked.insert(node);
        self.element_mut(node, "listen")
            .listeners
            .push((event.to_owned(), std::rc::Rc::from(handler)));
    }

    fn listen_window(&mut self, event: &str, handler: Handler) -> vapors_dom::WindowListener {
        self.page_keys.add(event, handler)
    }

    fn unlisten_window(&mut self, listener: vapors_dom::WindowListener) {
        self.page_keys.remove(listener);
    }

    fn current_text(&self, node: NodeId) -> Option<&str> {
        match self.resolve(node, "current_text") {
            Resolved::Node(found) => match &found.kind {
                Kind::Text(text) => Some(text),
                Kind::Element(_) => None,
            },
            Resolved::Reserved(descendant) => descendant.text(),
        }
    }

    fn current_attribute(&self, node: NodeId, name: &str) -> Option<&str> {
        match self.resolve(node, "current_attribute") {
            Resolved::Node(found) => found.element()?.attributes.get(name),
            Resolved::Reserved(descendant) => descendant.attribute(name),
        }
    }

    /// The properties map, which the person's edits also write: a typed
    /// `value` (`text_from_editor`, `write_number_text`), a toggled
    /// `checked` (`set_checked`), a dragged range.
    fn current_property(&self, node: NodeId, name: &str) -> Option<&PropertyValue> {
        self.arena
            .get(node, "current_property")
            .element()?
            .properties
            .get(name)
    }
}

impl vapors_dom::Listeners for Document {
    fn listeners_along(
        &self,
        target: NodeId,
        name: &str,
    ) -> Option<Vec<(NodeId, Vec<vapors_dom::Listener>)>> {
        self.contains(target)
            .then(|| self.listeners_chain(target, name))
    }
}

#[cfg(test)]
#[path = "dom_impl_detached_tests.rs"]
mod detached_tests;

#[cfg(test)]
#[path = "dom_impl_removal_walk_tests.rs"]
mod removal_walk_tests;
