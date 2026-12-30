//! T2 (N1 §6), in-crate until selection is the default: a page shaped
//! as gui-bench's Messages page (`ui/message_card.wisp`: rounded cards
//! with a shadow, a rounded avatar, a flex head of two spans) beside
//! plain rows. With selection on, every card is refused (E4: the
//! root's rounded corner) and made ordinary in its first update, the
//! rows stay compact, nothing panics, and the scene is selection off's.
//! Once S5 makes selection the default, gui-bench's Messages test
//! asserts the same refusal count with no switch.

use vapors_dom::instance::{
    Create, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{CompiledSheet, Dom, StyleKey};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

const FIX: &str = "see crates/elements/src/restyle_refused.rs (a refused row made ordinary after the \
    restyle); reproduce: cargo nextest run -p vapors-elements instance::messages_tests";
const SCOPE: &str = "vapors-elements/tests/instance_messages.wisp";
const CARDS: usize = 3;
const ROWS: usize = 3;

const fn key(line: &'static str, tag: &'static str, classes: &'static [&'static str]) -> StyleKey {
    StyleKey {
        site: line,
        scope: Some(SCOPE),
        tag,
        classes,
        toggles: &[],
        attributes: &[],
        style: None,
        bound: &[],
        winners: vapors_dom::Winners::Unanalysed,
    }
}

static MESSAGE: StyleKey = key("instance_messages.wisp:1", "div", &["message"]);
static AVATAR: StyleKey = key("instance_messages.wisp:2", "div", &["message-avatar"]);
static TEXT: StyleKey = key("instance_messages.wisp:3", "div", &["message-text"]);
static HEAD: StyleKey = key("instance_messages.wisp:4", "div", &["message-head"]);
static AUTHOR: StyleKey = key("instance_messages.wisp:5", "span", &["author"]);
static TIME: StyleKey = key("instance_messages.wisp:6", "span", &["time"]);
static BODY: StyleKey = key("instance_messages.wisp:7", "div", &["body"]);
static ROW: StyleKey = key("instance_messages.wisp:8", "div", &["row"]);
static CELL: StyleKey = key("instance_messages.wisp:9", "div", &["cell"]);

const fn element(key: &'static StyleKey, parent: Option<u16>) -> TemplateNode {
    TemplateNode {
        parent,
        kind: TemplateKind::Element(TemplateElement {
            key,
            create: Create::Keyed,
            hover_fill: false,
            region_root: false,
            bound: &[],
            toggles: &[],
        }),
    }
}

const fn hole(slot: u16, parent: u16) -> TemplateNode {
    TemplateNode {
        parent: Some(parent),
        kind: TemplateKind::Hole(slot),
    }
}

/// `message_card.wisp`'s markup, its avatar's colour from the sheet.
static CARD: Template = Template {
    site: "instance_messages.wisp:card",
    nodes: &[
        element(&MESSAGE, None),
        element(&AVATAR, Some(0)),
        hole(0, 1),
        element(&TEXT, Some(0)),
        element(&HEAD, Some(3)),
        element(&AUTHOR, Some(4)),
        hole(1, 5),
        element(&TIME, Some(4)),
        hole(2, 7),
        element(&BODY, Some(3)),
        hole(3, 9),
    ],
};

/// `<div class="row"><div class="cell"></div></div>`
static PLAIN: Template = Template {
    site: "instance_messages.wisp:row",
    nodes: &[element(&ROW, None), element(&CELL, Some(0))],
};

/// `message_card.wisp`'s rules, the avatar's bound colour as a rule.
const CSS: &str = "body { display: flex; flex-direction: column; gap: 8px; } \
    .message { position: relative; flex: none; display: flex; gap: 12px; box-sizing: border-box; padding: 16px 20px; border-radius: 12px; background-color: #ffffff; box-shadow: 0 4px 12px #1118271a; } \
    .message-avatar { flex: none; width: 36px; height: 36px; border-radius: 18px; color: #ffffff; font-size: 13px; font-weight: 600; display: flex; align-items: center; justify-content: center; background-color: #6366f1; } \
    .message-text { flex: 1; min-width: 0; } \
    .message-head { display: flex; align-items: baseline; gap: 8px; height: 20px; line-height: 20px; } \
    .author { font-size: 14px; font-weight: 600; color: #111827; } \
    .time { font-size: 13px; color: #6b7280; } \
    .body { font-size: 14px; line-height: 20px; color: #111827; } \
    .row { position: relative; flex: none; height: 20px; } \
    .cell { position: absolute; top: 0; left: 0; width: 10px; height: 10px; background-color: rgb(1 2 3); }";

fn viewport() -> Viewport {
    Viewport {
        width: 400.0,
        height: 600.0,
        scale: 1.0,
    }
}

/// The cards and rows, with selection on or off, updated.
fn page(selected: bool) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.select_compact(selected);
    doc.add_style(CompiledSheet::for_tests(SCOPE, CSS));
    let body = doc.body();
    for index in 0..CARDS {
        let record = RecordBuilder::new(4, 0)
            .text(&"AB")
            .text(&format_args!("Author {index}"))
            .text(&format_args!("09:4{index}"))
            .text(&"A message body long enough to wrap onto a second line of the card")
            .finish();
        let card = doc.mount_instance(&CARD, record);
        doc.append(body, card);
    }
    for _ in 0..ROWS {
        let row = doc.mount_instance(&PLAIN, RecordBuilder::new(0, 0).finish());
        doc.append(body, row);
    }
    doc.update(viewport()).expect("the page updates");
    doc
}

fn scene(doc: &Document) -> String {
    format!("{:?}", doc.painted().expect("updated").scene().to_scene())
}

#[test]
fn rounded_message_cards_are_made_ordinary_and_their_peers_stay_compact() {
    // Given, When: the Messages-shaped page with selection on
    let doc = page(true);

    // Then: every card refused by E4, every row compact, painted as
    // with selection off
    let counts = doc.compact_counts();
    assert_eq!(counts.mounted, CARDS + ROWS, "mounted compact\n{FIX}");
    assert_eq!((counts.refused_style, counts.live), (CARDS, ROWS), "{FIX}");
    assert_eq!(
        doc.arena.reserved(),
        ROWS,
        "only the rows' members reserved\n{FIX}"
    );
    assert_eq!(scene(&doc), scene(&page(false)), "{FIX}");
}
