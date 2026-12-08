use vapors_dom::Dom;
use vapors_elements::Document;
#[test]
fn hover_records_cover_both_fills_and_refuse_a_skipped_paint() {
    for (scenario, y) in [("app", 674.), ("list", 122.)] {
        let a = (scenario == "app").then(|| super::support::with_rows(3000));
        let l = (scenario == "list").then(|| super::list_support::list_of(1000000));
        let d = a
            .as_ref()
            .map(|m| &m.document)
            .unwrap_or_else(|| &l.as_ref().unwrap().document);
        let update = || {
            if let Some(m) = &a {
                super::support::refresh(m)
            } else {
                super::list_support::frame(l.as_ref().unwrap())
            }
        };
        let hit = |y| {
            Document::pointer_moved(d, [760., y]);
            update();
            d.borrow().painted().unwrap().paint_epoch()
        };
        let first = hit(y);
        let second = hit(y + 104.);
        let third = hit(y + 52.);
        let p = d.borrow();
        let paint = p.painted().unwrap();
        assert_ne!(second, third);
        assert!(paint.changed_fills(first).is_none());
        let deltas = paint
            .changed_fills(second)
            .expect("all changed painted slots accounted for");
        assert_eq!(deltas.len(), 2);
        drop(p);
        let mut doc = d.borrow_mut();
        let body = doc.body();
        let overlay = doc.create_element("div");
        doc.set_attribute(overlay,"style","position:absolute;top:32px;left:32px;width:80px;height:40px;background-color:#fff;box-shadow:0 8px 5px #000;");
        doc.append(body, overlay);
        drop(doc);
        hit(y);
        assert!(d.borrow().painted().unwrap().changed_fills(third).is_none());
    }
}
