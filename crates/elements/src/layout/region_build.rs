//! The build guard (E559 P2 slice 3): whether a hinted element's subtree
//! is laid out as a region, judged before layout on a scratch build of
//! its boxes with the record guard's own answers (`region_style.rs`). A
//! subtree it admits whose record would be refused fails the debug check
//! (`region_build_check.rs`).

use rustc_hash::FxHashMap;
use vapors_dom::NodeId;

use super::Refused;
use super::guard_style::{member, root_part, root_style};
use crate::layout::boxes::{Source, build_members};
use crate::layout::build_scratch::BuildScratch;
use crate::layout::lane::FRAMED_CHILDREN;
use crate::layout::layout_box::{Content, LayoutBox};

#[cfg(test)]
thread_local! {
    /// Each hinted root the build guard refused (test only: never
    /// drained outside tests) on this thread, and why
    /// (`None`: no member); every build counts, the debug check's too.
    static REFUSED: std::cell::RefCell<Vec<(NodeId, Option<Refused>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The refusals noted on this thread since the last take.
#[cfg(test)]
pub(crate) fn take_refused() -> Vec<(NodeId, Option<Refused>)> {
    REFUSED.with(|refused| std::mem::take(&mut *refused.borrow_mut()))
}

/// Whether only roots in the row program's form stand as regions
/// (`region_row.rs`): every build outside this crate's tests. A root of
/// any other form is laid out as main lays it out, by ordinary boxes.
///
/// Relaxed in this crate's tests, which admit every form the judge
/// admits unless a test asks for [`production_selection`]: the tests of
/// the nested evaluator, records, paint and hits lay out regions of
/// other forms (lead E664). It is retired when another form ships, or
/// with the nested evaluator.
pub(crate) fn rows_only() -> bool {
    #[cfg(test)]
    return ROWS_ONLY.get();
    #[cfg(not(test))]
    true
}

#[cfg(test)]
thread_local! {
    static ROWS_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Production's selection on this thread until the returned value drops.
#[cfg(test)]
pub(crate) fn production_selection() -> impl Drop {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            ROWS_ONLY.set(false);
        }
    }
    ROWS_ONLY.set(true);
    Restore
}

/// Whether `node`'s own used style could be a row's in the form: asked
/// before any member box is built, so a hinted root of another form
/// costs a style read.
pub(crate) fn may_be_row(used: &crate::style::UsedMap, node: NodeId) -> bool {
    let used = used.get(&node);
    used.is_some_and(|used| super::row::root_in_form(&used.layout))
}

/// Whether `node` is hinted and its subtree admitted with one member or
/// more; and then whether it is a row in the row program's form
/// (`region_row_form.rs`), the roots whose answers are proven free of
/// their parent's width (`boxes.rs` `add_element`).
#[inline]
pub(crate) fn region_root(source: &Source<'_>, node: NodeId) -> Option<bool> {
    let hinted = source
        .arena
        .get(node, "region hint")
        .element()
        .is_some_and(|e| e.region_hint);
    if !hinted {
        return None;
    }
    hinted_root(source, node)
}

/// [`region_root`] for a hinted element.
// Kept out of line: called from every box's ordinary path, which must
// not grow by this region-only code (E674).
#[inline(never)]
fn hinted_root(source: &Source<'_>, node: NodeId) -> Option<bool> {
    if let Some(instance) = crate::layout::boxes::instance::node_free(source, node) {
        return Some(node_free_root(source, node, instance));
    }
    // before the repeat lookup, which hashes the subtree: a hinted root
    // of another form costs a style read
    if rows_only() && !may_be_row(source.used, node) {
        refused(node, Some(Refused::NotARow(node)));
        return None;
    }
    source.guard_built.note_candidate();
    if let Some(row) = super::repeat::repeated(source, node) {
        #[cfg(debug_assertions)]
        assert_guard_agrees(source, node, row);
        source.guard_built.hold_repeat(node);
        return Some(row);
    }
    let mut scratch = BuildScratch::new();
    let why = match admitted(source, node, &mut scratch) {
        Ok((members, row)) if members > 0 => {
            source
                .guard_built
                .hold(node, std::mem::take(&mut scratch.boxes));
            super::repeat::admit(source, node, row);
            return Some(row);
        }
        Ok(_) => None,
        Err(refused) => Some(refused),
    };
    refused(node, why);
    None
}

/// A compact instance's root stands as a region: its members are its
/// template's boxes, held for its first ask, each judged by its
/// template style as a node member is; `false`, no row of the row
/// program's form. A root the verdict refuses is refused late
/// (`refuse_late`) and stands with no build held: the update is refused
/// after the box build, before any layout reads it (`update_late.rs`).
fn node_free_root(
    source: &Source<'_>,
    root: NodeId,
    instance: &crate::dom_keyed::instance::Instance,
) -> bool {
    use crate::layout::boxes::instance::element_indices;
    if let Some(refusal) = late_refusal(source, root, instance) {
        refuse_late(source, root, refusal);
        return false;
    }
    let mut scratch = BuildScratch::new();
    build_members(source, root, &mut scratch);
    let element_boxes =
        (scratch.boxes.iter().skip(1)).filter(|b| matches!(b.content, Content::Element(_)));
    assert_eq!(
        element_boxes.count(),
        element_indices(instance).len(),
        "every template element of {root:?} has its box (boxes_instance.rs)"
    );
    source
        .guard_built
        .hold(root, std::mem::take(&mut scratch.boxes));
    false
}

/// Why layout's verdict refuses the compact root `root`, if it does,
/// and whether a test injected the refusal. The style pass asks the
/// same verdict of the same styles, so a row it admitted is admitted
/// here.
fn late_refusal(
    source: &Source<'_>,
    root: NodeId,
    instance: &crate::dom_keyed::instance::Instance,
) -> Option<(String, bool)> {
    use super::guard_style::{Verdict, node_free_verdict};
    #[cfg(test)]
    if REFUSE_LATE.with(std::cell::Cell::get) == Some(root) {
        return Some(("a refusal the test injected".to_owned(), true));
    }
    match node_free_verdict(root, source.used.get(&root).map(|used| &**used), instance) {
        Ok(Verdict::Admitted) => None,
        Ok(Verdict::Unstyled) => Some((format!("{:?}", Refused::Unresolved(root)), false)),
        Err(why) => Some((format!("{why:?}"), false)),
    }
}

/// Records `root`, refused late for `why`, for the update to refuse
/// (`update_late.rs`). Debug builds panic first, as the proof mode
/// does, unless a test injected the refusal to reach this path.
fn refuse_late(source: &Source<'_>, root: NodeId, (why, injected): (String, bool)) {
    assert!(
        !cfg!(debug_assertions) || injected,
        "the compact instance at {root:?} is refused as a region ({why}); only an admitted row reaches layout \
         compact: the style pass makes a refused row ordinary first (restyle_refused.rs), and the proof mode \
         admits no other; reproduce: cargo nextest run -p vapors-elements instance::"
    );
    source.guard_built.refuse_late(root, why);
}

/// Notes, for the tests, why `node` is no region root.
fn refused(node: NodeId, why: Option<Refused>) {
    #[cfg(test)]
    REFUSED.with(|refused| refused.borrow_mut().push((node, why)));
    #[cfg(not(test))]
    let _ = (node, why);
}

/// Panics unless the guard, run in full on `root`, admits it with the
/// verdict `row` that it took from the root it repeats.
#[cfg(debug_assertions)]
fn assert_guard_agrees(source: &Source<'_>, root: NodeId, row: bool) {
    let guard = admitted(source, root, &mut BuildScratch::new());
    let agrees = matches!(guard, Ok((members, guard_row)) if members > 0 && guard_row == row);
    assert!(
        agrees,
        "root {root:?} took the verdict of an earlier root (a row in the form: {row}) but the guard answers \
         {guard:?}: region_repeat.rs same_node does not compare something the guard reads; add it there; \
         reproduce: cargo nextest run -p vapors-elements layout::region::repeat_tests"
    );
}

/// [`admits`] and whether the root is a row in the form; held to the
/// row form where only rows stand: by the root's style before its
/// members are built, by their boxes after.
fn admitted(
    source: &Source<'_>,
    root: NodeId,
    scratch: &mut BuildScratch,
) -> Result<(usize, bool), Refused> {
    if rows_only() && !may_be_row(source.used, root) {
        return Err(Refused::NotARow(root));
    }
    let (members, rounded) = admits(source, root, scratch)?;
    let row = super::row::in_form(&scratch.boxes);
    if rows_only() && !row {
        return Err(Refused::NotARow(root));
    }
    match rounded {
        Some(member) if !row => Err(Refused::Rounded(member)),
        _ => Ok((members, row)),
    }
}

/// How many members `root`'s subtree holds when it may be a region, and
/// a member of them with a rounded corner, if any (the caller holds
/// such a root to the row form, `region_style.rs` `rounded`); else the
/// first reason it may not. `scratch` is left holding the members'
/// boxes as built.
fn admits(
    source: &Source<'_>,
    root: NodeId,
    scratch: &mut BuildScratch,
) -> Result<(usize, Option<NodeId>), Refused> {
    let used = source.used.get(&root).ok_or(Refused::Unresolved(root))?;
    root_style(root, used)?;
    root_part(root, used)?;
    build_members(source, root, scratch);
    judge(source, root, &scratch.boxes)
}

fn judge(
    source: &Source<'_>,
    root: NodeId,
    boxes: &[LayoutBox],
) -> Result<(usize, Option<NodeId>), Refused> {
    if let Some(crowded) = boxes.iter().find(|b| b.children.len() >= FRAMED_CHILDREN) {
        return Err(Refused::Framable(crowded.element_in(0).unwrap_or(root)));
    }
    let by_node: FxHashMap<NodeId, &LayoutBox> = boxes
        .iter()
        .filter_map(|b| match b.content {
            Content::Element(node) => Some((node, b)),
            _ => None,
        })
        .collect();
    let (mut members, mut rounded) = (0, None);
    let mut stack: Vec<NodeId> = source.arena.each_child(root).collect();
    while let Some(node) = stack.pop() {
        if source.arena.get(node, "region build").element().is_none() {
            continue;
        }
        let used = source.used.get(&node).ok_or(Refused::Unresolved(node))?;
        if used.layout.display == taffy::Display::None {
            continue;
        }
        let own = by_node.get(&node).ok_or(Refused::Inline(node))?;
        member(node, used, Some(own))?;
        if super::guard_style::rounded(used) {
            rounded.get_or_insert(node);
        }
        members += 1;
        stack.extend(source.arena.each_child(node));
    }
    Ok((members, rounded))
}

#[cfg(test)]
thread_local! {
    /// The root layout refuses late, for the test of the release path
    /// (`instance_late_refusal_tests.rs`).
    static REFUSE_LATE: std::cell::Cell<Option<NodeId>> = const { std::cell::Cell::new(None) };
}

/// Makes layout refuse `root` late, or no root with `None`; the test
/// resets it when done.
#[cfg(test)]
pub(crate) fn refuse_late_for_tests(root: Option<NodeId>) {
    REFUSE_LATE.with(|cell| cell.set(root));
}
