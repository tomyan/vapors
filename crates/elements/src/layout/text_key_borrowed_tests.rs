//! A borrowed text key against the owned key of the same run: equal and
//! hashed alike when the runs are equal, and unequal when any one part
//! differs (`text_key_borrowed.rs`); and the lookups of a cache that
//! holds a run's layout build no owned key.

use vapors_dom::NodeId;
use vapors_text::{Align, FontSystem, LineHeight};

use super::super::inline::{InlineRun, InlineSpan};
use super::super::text_cache::TextCache;
use super::super::text_key::{Key, KeyLike, KeyRef, ShapeLike, ShapeRef, owned_keys_built};
use crate::style::{Face, TextStyle};

fn style() -> TextStyle {
    TextStyle {
        face: Face::Geist,
        size: 16.0,
        weight: 400.0,
        line_height: LineHeight::Normal,
        color: vapors_scene::Color::default(),
        letter_spacing: 0.0,
        align: Align::Start,
        italic: false,
    }
}

/// "some words" with one span over "some".
fn base() -> InlineRun {
    let span = InlineSpan {
        node: NodeId(1),
        range: 0..4,
        visible: true,
        style: style(),
    };
    InlineRun {
        text: "some words".to_owned(),
        style: style(),
        visible: true,
        spans: vec![span],
    }
}

/// A named change to the base run.
type Change = (&'static str, fn(&mut InlineRun));

const CHANGES: [Change; 10] = [
    ("the text", |run| run.text = "some wordz".to_owned()),
    ("a longer text", |run| run.text.push('s')),
    ("the size", |run| run.style.size = 17.0),
    ("italic", |run| run.style.italic = true),
    ("visibility", |run| run.visible = false),
    ("no span", |run| run.spans.clear()),
    ("the span's range", |run| run.spans[0].range = 0..5),
    ("the span's visibility", |run| run.spans[0].visible = false),
    ("the span's weight", |run| run.spans[0].style.weight = 700.0),
    ("a second span", |run| run.spans.push(run.spans[0].clone())),
];

/// `base()` at 80 px and scale 1 with one part changed, each named: a
/// part of the run, the width, or the scale.
fn variants() -> Vec<(&'static str, InlineRun, Option<f32>, f32)> {
    let mut out: Vec<_> = (CHANGES.iter())
        .map(|(part, change)| {
            let mut run = base();
            change(&mut run);
            (*part, run, Some(80.0), 1.0)
        })
        .collect();
    out.push(("the width", base(), Some(81.0), 1.0));
    out.push(("no width", base(), None, 1.0));
    out.push(("the scale", base(), Some(80.0), 2.0));
    out
}

/// Whether a lookup by `run` as it stands finds what `owned` keeps.
fn finds(owned: &Key, run: &InlineRun, width: Option<f32>, scale: f32) -> bool {
    let mut kept = std::collections::HashSet::new();
    kept.insert(owned.clone());
    let shape = ShapeRef::of(run, scale);
    let key = KeyRef::at(&shape, width);
    let key: &dyn KeyLike = &key;
    kept.contains(key)
}

#[test]
fn a_borrowed_key_finds_the_owned_key_of_an_equal_run() {
    // Given: an owned key, and an equal run held elsewhere (another node holds its span)
    let owned = Key::of(&base(), Some(80.0), 1.0);
    let mut again = base();
    again.spans[0].node = NodeId(2);

    // When, Then
    assert!(finds(&owned, &again, Some(80.0), 1.0));
}

#[test]
fn a_borrowed_key_misses_the_owned_key_of_a_run_that_differs_in_any_one_part() {
    // Given
    let owned = Key::of(&base(), Some(80.0), 1.0);

    for (part, run, width, scale) in variants() {
        // When
        let found = finds(&owned, &run, width, scale);

        // Then
        assert!(
            !found,
            "a run differing in {part} found the base run's entry"
        );
        // and the differing run's own key is found by it
        assert!(
            finds(&Key::of(&run, width, scale), &run, width, scale),
            "{part}"
        );
    }
}

/// `shape` reporting another hash: two different runs whose hashes
/// collide, which only the comparison of parts tells apart.
struct Collides<'a>(&'a dyn ShapeLike, u64);

impl ShapeLike for Collides<'_> {
    fn hash(&self) -> u64 {
        self.1
    }
    fn text(&self) -> &str {
        self.0.text()
    }
    fn style(&self) -> super::StyleKey {
        self.0.style()
    }
    fn visible(&self) -> bool {
        self.0.visible()
    }
    fn spans(&self) -> usize {
        self.0.spans()
    }
    fn span(&self, at: usize) -> super::SpanKey {
        self.0.span(at)
    }
    fn scale(&self) -> u32 {
        self.0.scale()
    }
}

/// A layout key over `Collides`, reporting another hash too.
struct KeyCollides<'a>(Collides<'a>, Option<u32>, u64);

impl KeyLike for KeyCollides<'_> {
    fn hash(&self) -> u64 {
        self.2
    }
    fn shape(&self) -> &dyn ShapeLike {
        &self.0
    }
    fn width(&self) -> Option<u32> {
        self.1
    }
}

#[test]
fn a_key_whose_hash_collides_with_another_s_is_told_apart_by_each_part() {
    // Given: the base run's owned key
    let owned = Key::of(&base(), Some(80.0), 1.0);
    let owned: &dyn KeyLike = &owned;
    let (shape_hash, key_hash) = (ShapeLike::hash(owned.shape()), KeyLike::hash(owned));

    for (part, run, width, scale) in variants() {
        // When: a run differing in one part reports the base's hashes
        let shape = ShapeRef::of(&run, scale);
        let collides = Collides(&shape, shape_hash);
        let key = KeyCollides(collides, width.map(f32::to_bits), key_hash);
        let key: &dyn KeyLike = &key;

        // Then
        assert!(key != owned, "{part}: equal hashes made the keys equal");
    }

    // and with equal parts and equal hashes the two are equal
    let run = base();
    let shape = ShapeRef::of(&run, 1.0);
    let key = KeyCollides(
        Collides(&shape, shape_hash),
        Some(80.0f32.to_bits()),
        key_hash,
    );
    let key: &dyn KeyLike = &key;
    assert!(key == owned);
}

#[test]
fn asking_again_for_a_kept_layout_builds_no_owned_key() {
    // Given: a run laid out at max-content and at a width
    let (mut fonts, mut cache) = (FontSystem::bundle_only(), TextCache::default());
    let run = base();
    let first = cache.layout(&mut fonts, 1.0, &run, None);
    let narrow = cache.layout(&mut fonts, 1.0, &run, Some(20.0));
    let before = owned_keys_built();

    // When: each is asked for again, and a width the max-content layout fits
    let again = cache.layout(&mut fonts, 1.0, &run, None);
    let narrow_again = cache.layout(&mut fonts, 1.0, &run, Some(20.0));
    let wide = cache.layout(&mut fonts, 1.0, &run, Some(4000.0));

    // Then
    assert_eq!(
        owned_keys_built(),
        before,
        "a kept layout was asked for with an owned key"
    );
    assert!(std::rc::Rc::ptr_eq(&first, &again) && std::rc::Rc::ptr_eq(&narrow, &narrow_again));
    assert!(
        std::rc::Rc::ptr_eq(&first, &wide),
        "the unwrapped layout stands in at a width it fits"
    );
    assert_eq!(cache.built(), 2);
}

#[test]
fn a_layout_asked_for_by_a_borrowed_key_is_kept_through_a_sweep_like_one_asked_for_by_an_owned_key()
{
    // Given: a run laid out, then asked for again in each of three later updates
    let (mut fonts, mut cache) = (FontSystem::bundle_only(), TextCache::default());
    let run = base();
    cache.begin(1);
    cache.layout(&mut fonts, 1.0, &run, Some(20.0));
    for _ in 0..3 {
        cache.begin(1);
        cache.layout(&mut fonts, 1.0, &run, Some(20.0));
    }

    // When: many other runs are laid out, enough to sweep
    for n in 0..64 {
        let mut other = base();
        other.text = format!("other {n}");
        other.spans.clear();
        cache.layout(&mut fonts, 1.0, &other, None);
    }
    let before = cache.built();
    cache.layout(&mut fonts, 1.0, &run, Some(20.0));

    // Then: the run's layout was kept, not built again
    assert_eq!(cache.built(), before);
}
