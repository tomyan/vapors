//! Compare incremental fixed flex text metrics and ink with a fresh document.
use super::support::*;
use crate::dashboard::MESSAGES_ITEM;
#[test]
fn fixed_text_baselines_and_ink_match_after_resize_edits_and_foreign_css() {
    use vapors_dom::Dom as _;
    let app = || {
        let m = crate::app::mount(1);
        m.active.set(MESSAGES_ITEM);
        m
    };
    let change = |m: &crate::app::Mounted, label: &str, foreign: bool| {
        let mut doc = m.document.borrow_mut();
        let avatar = by_class(&doc, "message-avatar")[0];
        let text = doc.children(avatar)[0];
        doc.set_text(text, label);
        if foreign {
            doc.add_global_style(vapors_dom::CompiledSheet::for_tests("changed-avatar", ".message > .message-avatar { width: 48px !important; height: 52px !important; padding-left: 5% !important; }"));
        }
    };
    let snapshot = |m: &crate::app::Mounted| {
        let doc = m.document.borrow();
        let paint = doc.painted().unwrap();
        let rects = [
            "message",
            "message-avatar",
            "message-text",
            "message-head",
            "body",
        ]
        .map(|c| rect(&doc, by_class(&doc, c)[0]));
        let texts = paint
            .scene()
            .items()
            .filter_map(|(item, _)| {
                let vapors_scene::Item::Text { text, origin, ink } = item else {
                    return None;
                };
                let layout = paint.text(text);
                let lines: Vec<_> = layout
                    .lines()
                    .map(|l| (l.text_range, l.baseline, l.advance))
                    .collect();
                Some((layout.text().to_string(), origin, ink, lines))
            })
            .collect::<Vec<_>>();
        (rects, texts)
    };
    // Given
    let candidate = app();
    refresh_at(&candidate, 1280.);
    for (index, (width, label, foreign)) in [
        (929.25, "LN", false),
        (640., "LN", false),
        (420., "Two long words", false),
        (1280., "W", false),
        (929.25, "W", true),
        (700., "W", true),
    ]
    .into_iter()
    .enumerate()
    {
        let fresh = app();
        // When
        if index != 1 && index != 5 {
            change(&candidate, label, foreign);
        }
        change(&fresh, label, foreign);
        refresh_at(&candidate, width);
        refresh_at(&fresh, width);
        // Then
        if foreign {
            let doc = candidate.document.borrow();
            assert_eq!(rect(&doc, by_class(&doc, "message-avatar")[0])[3], 52.);
        }
        assert_eq!(
            snapshot(&candidate),
            snapshot(&fresh),
            "{index} {width} {label}"
        );
    }
}
