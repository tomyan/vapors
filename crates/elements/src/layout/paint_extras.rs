//! What paint reads from the box of an image, svg, gpu surface or form
//! control, kept apart from `LayoutBox`: the boxes of a list's rows use
//! none of it, and inline it took about 200 bytes in every box.

use std::rc::Rc;

use vapors_dom::NodeId;

use super::layout_box::LayoutBox;

/// What paint reads from an image, svg, surface or form control's box.
#[derive(Default)]
pub(crate) struct PaintExtras {
    /// The image an `img` shows, for paint.
    pub(crate) image: Option<Rc<vapors_scene::RgbaImage>>,
    /// The icon an `svg` draws, for paint.
    pub(crate) icon: Option<Rc<vapors_text::Icon>>,
    /// What an svg on the shapes route draws (`svg_shapes`).
    pub(crate) svg_shapes: Option<Rc<crate::svg_shapes::SvgShapes>>,
    /// The name of the renderer a `gpu-surface` shows, for paint.
    pub(crate) surface: Option<Rc<str>>,
    /// The numbers of an `input type=range`, for paint (3-E3a).
    pub(crate) range: Option<crate::range::Range>,
    /// Whether an `input type=checkbox` is checked, for paint (3-E3b).
    pub(crate) checked: Option<bool>,
    /// Whether that checkbox is a switch (`switch.rs`).
    pub(crate) switch: bool,
    /// Whether the element is a text or number field (E6a, 3-E3c).
    pub(crate) text_field: bool,
    /// The placeholder an empty text or number field shows, for paint
    /// (`placeholder.rs`).
    pub(crate) placeholder: Option<String>,
    /// On a text or number field's run (its text), the field: paint
    /// keeps the field's text origin from this box, in the field's
    /// scroll frame when it scrolls (entry 44).
    pub(crate) run_of_field: Option<NodeId>,
    /// On a focused field's run, its caret and selection, for paint.
    pub(crate) text_marks: Option<crate::text_marks::TextMarks>,
}

impl PaintExtras {
    /// The record a box keeps: none when every field is unset, so a
    /// box that uses none of it allocates nothing. Every field is named,
    /// with no `..`, so a field added to the record and not here fails
    /// to compile.
    pub(crate) fn boxed(self) -> Option<Box<Self>> {
        let Self {
            image,
            icon,
            svg_shapes,
            surface,
            range,
            checked,
            switch,
            text_field,
            placeholder,
            run_of_field,
            text_marks,
        } = &self;
        let unset = image.is_none()
            && icon.is_none()
            && svg_shapes.is_none()
            && surface.is_none()
            && range.is_none()
            && checked.is_none()
            && !switch
            && !text_field
            && placeholder.is_none()
            && run_of_field.is_none()
            && text_marks.is_none();
        (!unset).then(|| Box::new(self))
    }
}

/// Each field of `PaintExtras` as paint reads it, unset on a box
/// without the record.
impl LayoutBox {
    fn extra<'a, T>(&'a self, field: impl FnOnce(&'a PaintExtras) -> Option<T>) -> Option<T> {
        self.extras.as_deref().and_then(field)
    }

    /// The record, made on a box without one: for `field_box::mark_run`,
    /// which sets a field's run's; any other box keeps its record
    /// through `PaintExtras::boxed`, which makes none for nothing set.
    pub(crate) fn extras_mut(&mut self) -> &mut PaintExtras {
        self.extras.get_or_insert_with(Box::default)
    }

    pub(crate) fn image(&self) -> Option<&Rc<vapors_scene::RgbaImage>> {
        self.extra(|e| e.image.as_ref())
    }

    pub(crate) fn icon(&self) -> Option<&Rc<vapors_text::Icon>> {
        self.extra(|e| e.icon.as_ref())
    }

    pub(crate) fn svg_shapes(&self) -> Option<&Rc<crate::svg_shapes::SvgShapes>> {
        self.extra(|e| e.svg_shapes.as_ref())
    }

    pub(crate) fn surface(&self) -> Option<&Rc<str>> {
        self.extra(|e| e.surface.as_ref())
    }

    pub(crate) fn range(&self) -> Option<&crate::range::Range> {
        self.extra(|e| e.range.as_ref())
    }

    pub(crate) fn checked(&self) -> Option<bool> {
        self.extra(|e| e.checked)
    }

    pub(crate) fn switch(&self) -> bool {
        self.extra(|e| Some(e.switch)).unwrap_or(false)
    }

    pub(crate) fn text_field(&self) -> bool {
        self.extra(|e| Some(e.text_field)).unwrap_or(false)
    }

    pub(crate) fn placeholder(&self) -> Option<&String> {
        self.extra(|e| e.placeholder.as_ref())
    }

    pub(crate) fn run_of_field(&self) -> Option<NodeId> {
        self.extra(|e| e.run_of_field)
    }

    pub(crate) fn text_marks(&self) -> Option<&crate::text_marks::TextMarks> {
        self.extra(|e| e.text_marks.as_ref())
    }
}

#[cfg(test)]
#[path = "paint_extras_tests.rs"]
mod tests;
