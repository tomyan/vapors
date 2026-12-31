//! Node-free pages whose template keys carry compiled winners, so their
//! elements take the share table's style and may take the kept styles
//! of an element of equal inputs (`instance_restyle_share.rs`). Every
//! rule of the user-agent sheet and of the page's sheet is one of each
//! key's conditional winners, tested on each element, so the winners
//! answer as the full cascade does.

use vapors_css::sheet_hash::sheet_hash;
use vapors_dom::instance::{Create, Record, Template, TemplateElement, TemplateKind, TemplateNode};
use vapors_dom::{
    BoundProperty, CompiledSheet, Dom, KeyWinners, NodeId, RuleRef, SheetRef, StyleKey, Winners,
};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::error::ElementError;

use super::test_page::viewport;

const SCOPE: &str = "vapors-elements/tests/instance_shared.wisp";

/// One template element below the root: its class, the class its toggle
/// slot sets, and whether it binds `style:width`.
pub(super) struct Member {
    pub(super) class: &'static str,
    pub(super) toggle: Option<&'static str>,
    pub(super) width: bool,
}

/// The template `<div class="row">` holding `members` in order, each key
/// compiled against `css`; toggle and bound slots numbered in order.
pub(super) fn template(css: &'static str, members: &[Member]) -> &'static Template {
    let winners = winners(css);
    let mut nodes = vec![TemplateNode {
        parent: None,
        kind: element(key("row", None, false, winners), &[], &[]),
    }];
    let (mut toggles, mut bound) = (0, 0);
    for member in members {
        let key = key(member.class, member.toggle, member.width, winners);
        let toggle = member.toggle.map(|class| {
            toggles += 1;
            (class, toggles - 1)
        });
        let width = member.width.then(|| {
            bound += 1;
            (BoundProperty::Width, bound - 1)
        });
        let kind = element(
            key,
            leak(toggle.into_iter().collect()),
            leak(width.into_iter().collect()),
        );
        nodes.push(TemplateNode {
            parent: Some(0),
            kind,
        });
    }
    Box::leak(Box::new(Template {
        site: "crates/elements/tests/instance_shared.wisp",
        nodes: leak(nodes),
    }))
}

/// A document holding one node-free row of `template` per record, under
/// `css`, the template's sheet, and `global`, a global sheet the
/// winners do not name; their roots.
pub(super) fn rows(
    template: &'static Template,
    (css, global): (&'static str, &'static str),
    records: &[Record],
) -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.set_node_free_proof(true);
    doc.add_style(CompiledSheet::for_tests(SCOPE, css));
    doc.add_global_style(CompiledSheet::for_tests("instance_shared_global", global));
    let body = doc.body();
    let mount = |record: &Record| {
        let root = doc.mount_instance(template, record.clone());
        doc.append(body, root);
        root
    };
    let roots = records.iter().map(mount).collect();
    (doc, roots)
}

/// What one update of `doc` refuses, as each error shows it; empty when
/// it updates.
pub(super) fn refusals(doc: &mut Document) -> Vec<String> {
    let Err(errors) = doc.update(viewport()) else {
        return Vec::new();
    };
    let refused = |error: &ElementError| match error {
        ElementError::Refused(why) => why.clone(),
        other => panic!("not a refusal: {other:?}"),
    };
    errors.iter().map(refused).collect()
}

/// The template `<div class="row"><div class="{outer}"><div
/// class="{inner}"></div></div></div>`, each key compiled against `css`.
pub(super) fn nested(css: &'static str, [outer, inner]: [&'static str; 2]) -> &'static Template {
    let winners = winners(css);
    let node = |parent, class| TemplateNode {
        parent,
        kind: element(key(class, None, false, winners), &[], &[]),
    };
    let nodes = vec![
        node(None, "row"),
        node(Some(0), outer),
        node(Some(1), inner),
    ];
    Box::leak(Box::new(Template {
        site: "crates/elements/tests/instance_shared.wisp",
        nodes: leak(nodes),
    }))
}

fn key(
    class: &'static str,
    toggle: Option<&'static str>,
    width: bool,
    winners: &'static KeyWinners,
) -> &'static StyleKey {
    let bound: &[BoundProperty] = if width { &[BoundProperty::Width] } else { &[] };
    Box::leak(Box::new(StyleKey {
        site: leak_str(format!(
            "crates/elements/tests/instance_shared.wisp:{class}"
        )),
        scope: Some(SCOPE),
        tag: "div",
        classes: leak(vec![class]),
        toggles: leak(toggle.into_iter().collect()),
        attributes: &[],
        style: None,
        bound,
        winners: Winners::Compiled(winners),
    }))
}

/// Winners naming every rule of the user-agent sheet and of `css` as
/// conditional, with no sheet blocking sharing.
fn winners(css: &'static str) -> &'static KeyWinners {
    let sheets = vec![
        (
            SheetRef::UserAgent,
            sheet_hash(vapors_css::user_agent::TEXT),
        ),
        (SheetRef::Scope(SCOPE), sheet_hash(css)),
    ];
    let user_agent = vapors_css::user_agent::sheet().rules.len();
    let own = vapors_css::parse(css)
        .expect("the page's sheet parses")
        .rules
        .len();
    let rule = |sheet: u8| {
        move |rule: usize| RuleRef {
            sheet,
            rule: u32::try_from(rule).expect("fits"),
        }
    };
    let conditional = (0..user_agent).map(rule(0)).chain((0..own).map(rule(1)));
    Box::leak(Box::new(KeyWinners {
        sheets: leak(sheets),
        base: &[],
        conditional: leak(conditional.collect()),
        blocked_by: &[],
        own: Some(1),
    }))
}

fn element(
    key: &'static StyleKey,
    toggles: &'static [(&'static str, u16)],
    bound: &'static [(BoundProperty, u16)],
) -> TemplateKind {
    TemplateKind::Element(TemplateElement {
        key,
        create: Create::Keyed,
        hover_fill: false,
        region_root: false,
        bound,
        toggles,
    })
}

fn leak<T>(items: Vec<T>) -> &'static [T] {
    items.leak()
}

fn leak_str(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}
