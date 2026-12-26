//! `InPlace`'s `Dom`: every call goes to its Document, counted when it
//! changes it, with node creations noted and inserts passed through
//! `InPlace::inserts`.

use vapors_dom::{
    AppearanceSink, BoundProperty, BoundValue, CompiledSheet, Dom, Handler, HitSource, Listener,
    Listeners, NodeId, PropertyValue, SceneTransformSink, StyleKey, WindowListener,
};

use super::in_place::InPlace;

impl Listeners for InPlace {
    fn listeners_along(&self, target: NodeId, name: &str) -> Option<Vec<(NodeId, Vec<Listener>)>> {
        self.doc.listeners_along(target, name)
    }
}

impl Dom for InPlace {
    fn create_element(&mut self, tag: &str) -> NodeId {
        let node = Dom::create_element(self.doc_mut(), tag);
        self.created(node)
    }
    fn create_keyed_element(&mut self, key: &'static StyleKey) -> NodeId {
        let node = Dom::create_keyed_element(self.doc_mut(), key);
        self.created(node)
    }
    fn create_fixed_text_element(&mut self, key: &'static StyleKey) -> NodeId {
        let node = Dom::create_fixed_text_element(self.doc_mut(), key);
        self.created(node)
    }
    fn create_baseline_text_row(&mut self, key: &'static StyleKey) -> NodeId {
        let node = Dom::create_baseline_text_row(self.doc_mut(), key);
        self.created(node)
    }
    fn create_text(&mut self, text: &str) -> NodeId {
        let node = Dom::create_text(self.doc_mut(), text);
        self.created(node)
    }
    fn append(&mut self, parent: NodeId, child: NodeId) {
        if self.inserts(parent, child, None) {
            Dom::append(self.doc_mut(), parent, child);
        }
    }
    fn insert_before(&mut self, parent: NodeId, child: NodeId, before: Option<NodeId>) {
        if self.inserts(parent, child, before) {
            Dom::insert_before(self.doc_mut(), parent, child, before);
        }
    }
    fn hint_hover_fill(&mut self, node: NodeId) {
        // not counted: it follows a creation in either order (`style_key.rs`)
        Dom::hint_hover_fill(&mut self.doc, node);
    }
    fn __hint_region_root(&mut self, node: NodeId) {
        // not counted, as the hover hint: it follows a creation
        Dom::__hint_region_root(&mut self.doc, node);
    }
    fn toggle_classes(&mut self, node: NodeId, toggles: &[(&str, bool)]) {
        Dom::toggle_classes(self.doc_mut(), node, toggles);
    }
    fn bind_style(&mut self, node: NodeId, property: BoundProperty, value: BoundValue) {
        Dom::bind_style(self.doc_mut(), node, property, value);
    }
    fn style_key(&self, node: NodeId) -> Option<&'static StyleKey> {
        Dom::style_key(&self.doc, node)
    }
    fn set_attribute(&mut self, node: NodeId, name: &str, value: &str) {
        Dom::set_attribute(self.doc_mut(), node, name, value);
    }
    fn set_text(&mut self, node: NodeId, text: &str) {
        Dom::set_text(self.doc_mut(), node, text);
    }
    fn set_property(&mut self, node: NodeId, name: &str, value: PropertyValue) {
        Dom::set_property(self.doc_mut(), node, name, value);
    }
    fn remove(&mut self, node: NodeId) {
        Dom::remove(self.doc_mut(), node);
    }
    fn listen(&mut self, node: NodeId, event: &str, handler: Handler) {
        Dom::listen(self.doc_mut(), node, event, handler);
    }
    fn listen_window(&mut self, event: &str, handler: Handler) -> WindowListener {
        Dom::listen_window(self.doc_mut(), event, handler)
    }
    fn unlisten_window(&mut self, listener: WindowListener) {
        Dom::unlisten_window(self.doc_mut(), listener);
    }
    fn add_style(&mut self, sheet: CompiledSheet<'_>) {
        Dom::add_style(self.doc_mut(), sheet);
    }
    fn add_global_style(&mut self, sheet: CompiledSheet<'_>) {
        Dom::add_global_style(self.doc_mut(), sheet);
    }
    fn declare_events(&mut self, names: &[&str]) {
        Dom::declare_events(self.doc_mut(), names);
    }
    fn watch_appearance(&mut self, anchor: NodeId, sink: AppearanceSink) {
        Dom::watch_appearance(self.doc_mut(), anchor, sink);
    }
    fn watch_hits(&mut self, anchor: NodeId, surface: &str, source: HitSource) {
        Dom::watch_hits(self.doc_mut(), anchor, surface, source);
    }
    fn hits_moved(&mut self, anchor: NodeId) {
        Dom::hits_moved(self.doc_mut(), anchor);
    }
    fn set_scene_transform(&mut self, anchor: NodeId, value: vapors_scene3d_model::Transform) {
        Dom::set_scene_transform(self.doc_mut(), anchor, value);
    }
    fn watch_scene_transform(&mut self, anchor: NodeId, sink: SceneTransformSink) {
        Dom::watch_scene_transform(self.doc_mut(), anchor, sink);
    }
    fn current_text(&self, node: NodeId) -> Option<&str> {
        Dom::current_text(&self.doc, node)
    }
    fn current_attribute(&self, node: NodeId, name: &str) -> Option<&str> {
        Dom::current_attribute(&self.doc, node, name)
    }
    fn current_property(&self, node: NodeId, name: &str) -> Option<&PropertyValue> {
        Dom::current_property(&self.doc, node, name)
    }
    fn set_text_if_changed(&mut self, node: NodeId, text: &str) {
        Dom::set_text_if_changed(self.doc_mut(), node, text);
    }
    fn set_attribute_if_changed(&mut self, node: NodeId, name: &str, value: &str) {
        Dom::set_attribute_if_changed(self.doc_mut(), node, name, value);
    }
    fn set_property_if_changed(&mut self, node: NodeId, name: &str, value: PropertyValue) {
        Dom::set_property_if_changed(self.doc_mut(), node, name, value);
    }
}
