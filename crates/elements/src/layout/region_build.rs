//! The build guard (E559 P2 slice 3): whether a hinted element's subtree
//! is laid out as a region, judged before layout on a scratch build of
//! its boxes with the record guard's own answers (`region_style.rs`). A
//! subtree it admits whose record would be refused fails the debug check
//! (`region_build_check.rs`).

use rustc_hash::FxHashMap;
use vapors_dom::NodeId;

use super::Refused;
use super::guard_style::{member, root_style};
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

/// Whether `node` is hinted and its subtree admitted with one member or more.
pub(crate) fn region_root(source: &Source<'_>, node: NodeId) -> bool {
    let hinted = source
        .arena
        .get(node, "region hint")
        .element()
        .is_some_and(|e| e.region_hint);
    if !hinted {
        return false;
    }
    let mut scratch = BuildScratch::new();
    let why = match admitted(source, node, &mut scratch) {
        Ok(members) if members > 0 => {
            source
                .guard_built
                .hold(node, std::mem::take(&mut scratch.boxes));
            return true;
        }
        Ok(_) => None,
        Err(refused) => Some(refused),
    };
    #[cfg(test)]
    REFUSED.with(|refused| refused.borrow_mut().push((node, why)));
    #[cfg(not(test))]
    let _ = why;
    false
}

/// [`admits`], held to the row form where only rows stand: by the
/// root's style before its members are built, by their boxes after.
fn admitted(
    source: &Source<'_>,
    root: NodeId,
    scratch: &mut BuildScratch,
) -> Result<usize, Refused> {
    if !rows_only() {
        return admits(source, root, scratch);
    }
    if !may_be_row(source.used, root) {
        return Err(Refused::NotARow(root));
    }
    let members = admits(source, root, scratch)?;
    if super::row::in_form(&scratch.boxes) {
        Ok(members)
    } else {
        Err(Refused::NotARow(root))
    }
}

/// How many members `root`'s subtree holds when it may be a region;
/// else the first reason it may not. `scratch` is left holding the
/// members' boxes as built.
pub(crate) fn admits(
    source: &Source<'_>,
    root: NodeId,
    scratch: &mut BuildScratch,
) -> Result<usize, Refused> {
    let used = source.used.get(&root).ok_or(Refused::Unresolved(root))?;
    root_style(root, used)?;
    build_members(source, root, scratch);
    judge(source, root, &scratch.boxes)
}

fn judge(source: &Source<'_>, root: NodeId, boxes: &[LayoutBox]) -> Result<usize, Refused> {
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
    let mut members = 0;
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
        members += 1;
        stack.extend(source.arena.each_child(node));
    }
    Ok(members)
}
