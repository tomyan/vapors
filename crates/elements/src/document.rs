//! The document: the node arena with `html` > `body` at its root, the
//! stylesheets, the errors the generated code's calls have caused, and
//! the result of the last update.

use crate::dom_keyed::instance::queries::Resolved;
use vapors_dom::NodeId;
use vapors_text::FontSystem;

use crate::arena::Arena;
use crate::error::ElementError;
use crate::node::{Element, Kind, Node};
use crate::painted::Painted;
use crate::style::Sheets;

/// The element tree a component mounts into. Share it as
/// `Rc<RefCell<Document>>`, which is what generated code takes.
pub struct Document {
    pub(crate) arena: Arena,
    pub(crate) hover_fill_sites: crate::node_map::NodeSet,
    pub(crate) keyed_texts: crate::keyed_texts::KeyedTexts,
    root: NodeId,
    body: NodeId,
    pub(crate) sheets: Sheets,
    pub(crate) fonts: FontSystem,
    pub(crate) painted: Option<Painted>,
    /// Whether anything shown may have changed (`update::Changes`).
    pub(crate) changes: crate::update::Changes,
    pub(crate) pointer: crate::events::Pointer,
    /// The focused element (3-E2a), `None` when the body has focus; and
    /// what the next `settle_focus` does (`focus_fixup`).
    pub(crate) focused: Option<NodeId>,
    pub(crate) settle: crate::focus_fixup::Settle,
    /// Whether the window has focus (`focus_window.rs`).
    pub(crate) window: crate::focus_window::Window,
    /// Where Space went down, for its click on keyup.
    pub(crate) space_on: Option<NodeId>,
    /// The link a followed click asks to open (`link.rs`).
    pub(crate) navigation: Option<crate::link::Navigation>,
    /// The modifier shortcuts take (`shortcuts`).
    pub(crate) shortcut_modifier: crate::ShortcutModifier,
    /// Each number field's last committed number and value (`number_committed`).
    pub(crate) committed: std::collections::HashMap<NodeId, crate::number_committed::Committed>,
    /// Each text field's editor (E6a).
    pub(crate) editors: crate::text_field::Editors,
    /// The events components dispatch themselves (`declare_events`),
    /// whose listeners the tree takes though it never fires them.
    pub(crate) declared_events: std::collections::BTreeSet<String>,
    /// Whether the last input was a key rather than a press (3-E2b):
    /// focus that arrives then matches `:focus-visible`.
    pub(crate) keyboard: bool,
    /// Parley layouts kept between updates.
    pub(crate) texts: crate::layout::TextCache,
    /// What changed since the last update, for restyle.
    pub(crate) dirty: crate::restyle::Dirty,
    /// The elements of the subtree being restyled (`restyle_subtree`):
    /// scratch for one subtree, empty between them and between updates.
    pub(crate) restyle_walk: Vec<NodeId>,
    /// The styles kept from the last update.
    pub(crate) kept: Option<crate::restyle::Kept>,
    /// The boxes the last update laid out, for the next to reuse.
    pub(crate) boxes: crate::layout::KeptBoxes,
    /// What the layout knows of its deferred rows (`row_defer.rs`).
    pub(crate) row_defer: crate::layout::row_defer::RowDefer,
    /// The style phase's checks, kept between updates.
    pub(crate) checks: crate::kept_checks::KeptChecks,
    /// The tree checks' answers kept per template (`check_answers`).
    pub(crate) check_answers: crate::check_answers::CheckAnswers,
    /// The last update's structural counts.
    pub(crate) counts: crate::UpdateCounts,
    /// Whether every element computed from compiled winners is held
    /// against the full cascade (`restyle_compiled`): debug builds, unless
    /// a test takes the release path (`Document::verify_as_release`).
    pub(crate) compare_every_element: bool,
    /// Each scroll container's offset.
    pub(crate) scroll: crate::scroll::Offsets,
    /// The offset each container's last `scroll` carried (`scroll_event`).
    pub(crate) scroll_reported: crate::scroll_event::Reported,
    pub(crate) sizes_reported: crate::resize_event::ReportedSizes,
    /// How opaque scroll thumbs are drawn now, 0 (hidden) to 255.
    pub(crate) thumb_alpha: u8,
    /// The images `img` elements show, by name.
    pub(crate) images: crate::images::Images,
    /// What the a11y mirror keeps between takes (R6).
    pub(crate) ax: crate::a11y_mirror_state::AxMirror,
    /// Each watched mesh anchor's appearance sink (`scene_sinks`).
    pub(crate) sinks: crate::node_map::NodeMap<vapors_dom::AppearanceSink>,
    /// Each watched scene anchor's hit source (`scene_hits`).
    pub(crate) scene_hits: crate::scene_hits::SceneHits,
    /// Each scene anchor's local transform and its sink
    /// (`scene_transforms`).
    pub(crate) scene_transforms: crate::scene_transforms::SceneTransforms,
    /// The elements holding each flag the pointer or focus moves
    /// (`flag_holders`).
    pub(crate) flags: crate::flag_holders::FlagHolders,
    /// The nodes removals visited for the scene maps (`scene_removed`).
    pub(crate) scene_map_visits: usize,
    /// The run-time shapes its items name and which elements use them
    /// (one-scene S4a), shared with each `Painted` so the painter takes
    /// the slots that changed. Per document: S5b's process registry
    /// issues table `ShapeId`s, and this run-time range stays apart.
    pub(crate) shapes: std::rc::Rc<std::cell::RefCell<crate::document_shapes::DocumentShapes>>,
    /// `<vapors:window>`'s listeners: heard after a key's own chain.
    pub(crate) page_keys: vapors_dom::WindowListeners,
    /// Whether components compile to instances here, and the scratch
    /// their mounts share (`instance.rs`, E712).
    pub(crate) instances: crate::dom_keyed::instance::Instances,
}

impl Document {
    pub(crate) fn has_hover_fill_sites(&self) -> bool {
        !self.hover_fill_sites.is_empty()
    }

    pub(crate) fn hovered_fill_site(&self) -> Option<NodeId> {
        if !self.has_hover_fill_sites() {
            return None;
        }
        // A hovered node freed since the hover was last tested is on no site.
        let mut node = self
            .pointer
            .hovered
            .filter(|node| self.arena.contains(*node))?;
        loop {
            if self.hover_fill_sites.contains(&node) {
                return Some(node);
            }
            node = self.parent(node)?;
        }
    }
    /// Nearest hovered ancestor with a compiled fill dependency, in CSS pixels.
    pub fn hover_fill_box(&self) -> Option<(NodeId, crate::BoxRect)> {
        let node = self.hovered_fill_site()?;
        Some((node, self.painted()?.border_box(node)?))
    }

    /// An empty document, `html` > `body`, with the user-agent sheet,
    /// laying text out with `fonts`.
    #[must_use]
    #[allow(clippy::too_many_lines)] // one struct literal: a line for each field of the document's state
    pub fn new(fonts: FontSystem) -> Self {
        let mut arena = Arena::default();
        let root = arena.insert(Node::new(Kind::Element(Element::new("html"))));
        let body = arena.insert(Node::new(Kind::Element(Element::new("body"))));
        arena.place("new", root, body, None);
        Self {
            arena,
            hover_fill_sites: crate::node_map::NodeSet::default(),
            keyed_texts: crate::keyed_texts::KeyedTexts::default(),
            root,
            body,
            sheets: Sheets::new(),
            fonts,
            painted: None,
            changes: crate::update::Changes::default(),
            pointer: crate::events::Pointer::default(),
            focused: None,
            settle: crate::focus_fixup::Settle::default(),
            window: crate::focus_window::Window::Focused,
            space_on: None,
            navigation: None,
            shortcut_modifier: crate::ShortcutModifier::default(),
            committed: std::collections::HashMap::new(),
            editors: crate::text_field::Editors::new(),
            declared_events: std::collections::BTreeSet::new(),
            keyboard: false,
            texts: crate::layout::TextCache::default(),
            dirty: crate::restyle::Dirty::default(),
            restyle_walk: Vec::new(),
            kept: None,
            boxes: crate::layout::KeptBoxes::default(),
            row_defer: crate::layout::row_defer::RowDefer::default(),
            checks: crate::kept_checks::KeptChecks::default(),
            check_answers: crate::check_answers::CheckAnswers::default(),
            counts: crate::UpdateCounts::default(),
            compare_every_element: cfg!(debug_assertions),
            instances: crate::dom_keyed::instance::Instances::default(),
            scroll: crate::scroll::Offsets::default(),
            scroll_reported: crate::scroll_event::Reported::default(),
            sizes_reported: crate::resize_event::ReportedSizes::default(),
            thumb_alpha: u8::MAX,
            images: crate::images::Images::default(),
            ax: crate::a11y_mirror_state::AxMirror::default(),
            sinks: crate::node_map::NodeMap::default(),
            scene_hits: crate::scene_hits::SceneHits::default(),
            scene_transforms: crate::scene_transforms::SceneTransforms::default(),
            flags: crate::flag_holders::FlagHolders::default(),
            scene_map_visits: 0,
            shapes: std::rc::Rc::new(std::cell::RefCell::new(
                crate::document_shapes::DocumentShapes::new(),
            )),
            page_keys: vapors_dom::WindowListeners::default(),
        }
    }

    /// Whether anything that would change the next update happened since
    /// the last call: the tree, an attribute, a text, a stylesheet, the
    /// pointer's hover and active state, or a scroll. An app that redraws on change
    /// asks this after each event. True for a new document, and while a
    /// `scroll` or a `resize` is owed (`Document::settle_scroll`), so an
    /// update that clamped an offset or resized a scroll container gets
    /// the frame that fires it.
    pub fn take_changed(&mut self) -> bool {
        // a refused scene hit is due in the next update (`scene_hit`)
        std::mem::replace(&mut self.changes.since_asked, false)
            || self.hit_refusals_pending()
            || self.scroll_owed()
            || self.resize_owed()
    }

    /// The `html` element.
    #[must_use]
    pub fn root(&self) -> NodeId {
        self.root
    }

    /// The `body` element, where components usually mount.
    #[must_use]
    pub fn body(&self) -> NodeId {
        self.body
    }

    /// Adds a global author stylesheet, after those already added.
    /// `name` is how errors refer to it. Refused once an analysed
    /// element (one made from a key with compiled winners) exists, and
    /// such an element is refused in a document holding one
    /// (build-time-styles.md, decision 2).
    ///
    /// # Errors
    ///
    /// An analysed element exists, naming it and the fix; or the CSS
    /// crate's refusal, with line and column. The sheet is not added.
    pub fn add_stylesheet(&mut self, name: &str, text: &str) -> Result<(), ElementError> {
        // a refused call changes nothing (`dom_keyed.rs`)
        self.sheets.add_rust(name, text)?;
        self.note_change();
        self.dirty.everything();
        Ok(())
    }

    /// Whether `node` is in the document (created and not removed).
    #[must_use]
    pub fn contains(&self, node: NodeId) -> bool {
        self.arena.contains(node)
    }

    /// The element's tag, or `None` for a text node.
    #[must_use]
    pub fn tag(&self, node: NodeId) -> Option<&str> {
        match self.resolve(node, "tag") {
            Resolved::Node(found) => found.element().map(|e| &*e.tag),
            Resolved::Reserved(descendant) => descendant.tag(),
        }
    }

    /// An element's attribute, or `None` when it has none of that name
    /// (or `node` is a text node).
    #[must_use]
    pub fn attribute(&self, node: NodeId, name: &str) -> Option<&str> {
        match self.resolve(node, "attribute") {
            Resolved::Node(found) => found.element()?.attributes.get(name),
            Resolved::Reserved(descendant) => descendant.attribute(name),
        }
    }

    /// The text of a text node, or `None` for an element.
    #[must_use]
    pub fn text(&self, node: NodeId) -> Option<&str> {
        match self.resolve(node, "text") {
            Resolved::Node(found) => match &found.kind {
                Kind::Text(text) => Some(text),
                Kind::Element(_) => None,
            },
            Resolved::Reserved(descendant) => descendant.text(),
        }
    }

    /// The children of `node`, in order.
    #[must_use]
    pub fn children(&self, node: NodeId) -> Vec<NodeId> {
        match self.resolve(node, "children") {
            Resolved::Node(found) => match found.node_free_instance() {
                Some(instance) => instance.children_of(node, 0),
                None => self.arena.children(node),
            },
            Resolved::Reserved(descendant) => descendant.children(),
        }
    }

    /// The parent of `node`, or `None` for the root and detached nodes.
    #[must_use]
    #[inline]
    pub fn parent(&self, node: NodeId) -> Option<NodeId> {
        // with no id reserved every id names a node: the read it was
        // before reserved ids, inlined where the engine walks
        if !self.arena.any_reserved() {
            return self.arena.parent_of(node, "parent");
        }
        self.parent_resolved(node)
    }

    /// Every element under the root, the root first, in document order.
    #[must_use]
    pub fn elements(&self) -> Vec<NodeId> {
        self.elements_under(self.root)
    }

    /// Every element under `root`, `root` first, in document order, a
    /// node-free root's members among them.
    pub(crate) fn elements_under(&self, root: NodeId) -> Vec<NodeId> {
        let mut elements = Vec::new();
        for node in crate::check::elements(&self.arena, root) {
            elements.push(node);
            // a node-free root's descendants follow it, as its subtree would
            let found = self.arena.get(node, "elements");
            if let Some(instance) = found.node_free_instance() {
                elements.extend(instance.element_ids(node));
            }
        }
        elements
    }
}
