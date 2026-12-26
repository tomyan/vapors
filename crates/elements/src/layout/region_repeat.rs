//! A hinted root that repeats one admitted earlier in the same box build
//! takes that root's verdict, and its members' boxes are not built for
//! the guard (E671): a list of identical rows otherwise builds every
//! root's members only to prove what the first proved, and drops each
//! build when the root takes the first's answers (`alike.rs`).
//!
//! Two roots repeat when everything the guard reads of them is equal,
//! compared in full, never by a hash: `same_node` below names it. The
//! guard reads a root's and each descendant's used style, each element's
//! kind (tag, attributes, properties, the compiler's fixed-text and
//! baseline-row marks), each text's string and the shape of the subtree
//! (`region_build.rs` `admits`, `region_style.rs`, `region_row_form.rs`,
//! `boxes.rs`). The focused field's marks (`source.text_marks`) are by
//! node and not compared: a text field is never a member (`Painter`)
//! nor an admitted root (no members). A debug build runs the guard on every root that
//! repeats and panics when its verdict is not the one taken.
//!
//! A root that repeats holds no guard build. At layout it takes the
//! earlier root's answers and a copy of its record (`region_reuse.rs`);
//! if that lookup misses, the evaluator builds its members then
//! (`region_nested_keep.rs` `taken`).

use std::rc::Rc;

use vapors_dom::NodeId;

use crate::layout::Source;
use crate::node::Kind;

/// The roots admitted so far this build, by `shape_hash`: where a
/// repeat is looked for.
pub(crate) type Admitted = rustc_hash::FxHashMap<u64, Vec<(NodeId, bool)>>;

/// A hash of the tags, texts and shape of the subtree at `root`: it only
/// finds the earlier roots worth comparing, and `same_node` decides.
/// Texts are in it so that a list of rows whose texts differ compares
/// each root with few earlier ones, not with every one.
fn shape_hash(source: &Source<'_>, root: NodeId) -> u64 {
    use std::hash::{Hash, Hasher};
    fn walk(source: &Source<'_>, node: NodeId, hasher: &mut rustc_hash::FxHasher) {
        match &source.arena.get(node, "repeat").kind {
            Kind::Text(_) if omitted(Input::Text) => 0u8.hash(hasher),
            Kind::Text(text) => (0u8, text).hash(hasher),
            Kind::Element(element) => {
                let tag = (!omitted(Input::Kind)).then_some(&*element.tag);
                (1u8, tag).hash(hasher);
                for child in source.arena.each_child(node) {
                    walk(source, child, hasher);
                }
                2u8.hash(hasher);
            }
        }
    }
    let mut hasher = rustc_hash::FxHasher::default();
    walk(source, root, &mut hasher);
    hasher.finish()
}

/// Whether the earlier root this one repeats is a row in the form, when
/// it repeats one.
pub(super) fn repeated(source: &Source<'_>, root: NodeId) -> Option<bool> {
    let admitted = source.guard_built.admitted();
    let earlier = admitted.get(&shape_hash(source, root))?;
    let found = earlier
        .iter()
        .find(|(first, _)| same_node(source, *first, root));
    found.map(|&(_, row)| row)
}

/// Notes `root`, admitted by the guard, for later roots to repeat.
pub(super) fn admit(source: &Source<'_>, root: NodeId, row: bool) {
    let shape = shape_hash(source, root);
    let mut admitted = source.guard_built.admitted_mut();
    admitted.entry(shape).or_default().push((root, row));
}

/// Whether the subtrees at `a` and `b` are equal in all the guard reads.
fn same_node(source: &Source<'_>, a: NodeId, b: NodeId) -> bool {
    let (node_a, node_b) = (source.arena.get(a, "repeat"), source.arena.get(b, "repeat"));
    let own = match (&node_a.kind, &node_b.kind) {
        (Kind::Text(ours), Kind::Text(theirs)) => omitted(Input::Text) || ours == theirs,
        (Kind::Element(ours), Kind::Element(theirs)) => {
            same_style(source, a, b)
                && (omitted(Input::Kind)
                    || (ours.tag == theirs.tag
                        && ours.attributes.same(&theirs.attributes)
                        && ours.properties == theirs.properties
                        && ours.fixed_text_site == theirs.fixed_text_site
                        && ours.baseline_row_site == theirs.baseline_row_site))
        }
        _ => false,
    };
    own && same_children(source, a, b)
}

/// Whether `a` and `b` have equal used styles, or both have none: one
/// shared style (keyed elements styled alike, `style/used_share.rs`),
/// else two that compare equal field by field.
fn same_style(source: &Source<'_>, a: NodeId, b: NodeId) -> bool {
    if omitted(Input::Style) {
        return true;
    }
    match (source.used.get(&a), source.used.get(&b)) {
        (Some(ours), Some(theirs)) => Rc::ptr_eq(ours, theirs) || ours == theirs,
        (None, None) => true,
        _ => false,
    }
}

/// Whether `a` and `b` hold as many children, each equal in turn.
fn same_children(source: &Source<'_>, a: NodeId, b: NodeId) -> bool {
    let (mut ours, mut theirs) = (source.arena.each_child(a), source.arena.each_child(b));
    loop {
        match (ours.next(), theirs.next()) {
            (None, None) => return true,
            (Some(ours), Some(theirs)) if same_node(source, ours, theirs) => {}
            _ => return false,
        }
    }
}

/// One of the inputs `same_node` compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Input {
    Style,
    Kind,
    Text,
}

#[cfg(test)]
thread_local! {
    static OMITTED: std::cell::Cell<Option<Input>> = const { std::cell::Cell::new(None) };
}

/// Whether `input` is left out of the comparison and the hash: never
/// outside the tests that prove the debug cross-check catches an input left out.
fn omitted(input: Input) -> bool {
    #[cfg(test)]
    return OMITTED.get() == Some(input);
    #[cfg(not(test))]
    {
        let _ = input;
        false
    }
}

/// `input` left out of the comparison on this thread until the returned
/// value drops.
#[cfg(test)]
pub(crate) fn omitting(input: Input) -> impl Drop {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            OMITTED.set(None);
        }
    }
    OMITTED.set(Some(input));
    Restore
}
