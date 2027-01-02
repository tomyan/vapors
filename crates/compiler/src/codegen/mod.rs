//! Code generation: a parsed component to one readable Rust file.
//!
//! The file holds the `<style>` text as a constant, a props struct
//! with defaults, the component struct holding its signals and memos,
//! and `mount_before`, which runs the `<script>` statements and then
//! builds the template through the `Dom` trait: each `{expr}` hole
//! and expression attribute gets its own effect, each `{if}` and
//! `{for}` an anchor and a call into `vapors_dom::blocks`.

mod allowances;
pub(crate) mod attribute_kind;
pub(crate) mod attribute_refusals;
mod basic_shape_attributes;
mod bind_this_shape;
mod blocks;
mod component_anchor;
mod component_tag;
mod detached_root;
pub(crate) mod dom_type;
mod element;
mod element_bind;
mod element_bind_this;
mod element_class;
mod emit;
mod events_decl;
mod for_block;
mod format;
mod handler_capture;
mod instance_emit;
mod instance_judge;
mod instance_subtree_emit;
mod instance_subtree_style;
mod instance_subtrees;
pub(crate) mod key_parts;
mod key_winners;
pub(crate) mod known_dom;
mod names;
mod paint_attributes;
mod passes;
mod prop_suggestion;
mod props_index;
mod region_centred;
mod region_judge;
mod region_pill;
mod region_select;
mod region_unmatched;
mod render_dynamic;
mod script;
mod script_dispatcher;
mod script_hoist;
mod script_syntax;
mod script_uses;
mod shell;
mod shell_methods;
mod shell_sheet;
mod snippet_list;
mod snippet_params;
mod snippets;
mod style_binding;
pub(crate) mod style_key;
mod syn_map;
mod tag_path;
mod tag_props;
mod text;
mod unwrap;
mod window;

use std::collections::HashSet;

use crate::CompileError;
use crate::ast::Component;
use crate::build::DomPath;
use crate::source::Source;
use crate::styles::OtherSheets;
use emit::Emitter;
pub use props_index::PropsIndex;

/// The template emitted with node counters of `width` digits.
fn emit_template<'a>(
    component: &Component,
    source: &'a Source,
    info: &'a script::ScriptInfo,
    (width, index, dom): (usize, Option<&'a PropsIndex>, DomPath),
    (winners, known_names): (
        Option<&'a key_winners::Winners<'a>>,
        Option<HashSet<String>>,
    ),
) -> Result<Emitter<'a>, Vec<CompileError>> {
    let mut emitter = Emitter::new(source, info).with_width(width);
    emitter.dom_path = dom;
    emitter.winners = winners;
    emitter.known_names = known_names;
    if dom == DomPath::Elements {
        let reactive = |name: &str| info.unwrappable.iter().any(|signal| signal == name);
        let risks = instance_subtree_style::risks(component.style.as_ref());
        emitter.instance_subtrees =
            instance_subtrees::subtrees(&component.template, &reactive, &risks);
    }
    component.site_name().clone_into(&mut emitter.site_name);
    if let Some(index) = index {
        emitter = emitter.with_index(index);
    }
    let mut emitter = emitter.with_scope(component.style.is_some() && component.scope.is_some());
    emitter.indent(3);
    // a refusal stops the emission; the props refused before it stand
    if let Err(err) = emitter.emit_template_nodes(&component.template) {
        let mut errors = std::mem::take(&mut emitter.tags.errors);
        errors.push(err);
        return Err(errors);
    }
    Ok(emitter)
}

/// Generates the Rust for a parsed component. Node names are a stem and
/// a counter of one width for the whole component (`text03`, `text13`
/// in a template of more than ten), found by emitting once to count
/// them, and once more at that width when it is over 1. A last
/// emission knows those names, which `detached_root` judges by.
///
/// # Errors
/// A [`CompileError`] for a script or expression that does not parse,
/// a signal or prop without a type, a binding that cannot be wired,
/// or a feature that is deferred (snippets, component children).
pub fn generate(component: &Component) -> Result<String, CompileError> {
    generated(component, None, &OtherSheets::default(), DomPath::Elements)
        .map(|(code, _)| code)
        .map_err(|mut errors| errors.remove(0))
}

/// [`generate`], checking each component tag against the props `index`
/// holds for the component it names.
///
/// # Errors
/// As [`generate`]; and a tag passing a prop its component does not
/// declare, the first such.
pub fn generate_with(component: &Component, index: &PropsIndex) -> Result<String, CompileError> {
    generate_checked(component, index, &OtherSheets::default())
        .map(|generated| generated.code)
        .map_err(|mut errors| errors.remove(0))
}

/// The props check's findings for one component.
struct Checked {
    errors: Vec<CompileError>,
    unchecked: Vec<String>,
}

/// What [`generate_checked`] made of a component.
#[derive(Debug)]
pub struct Generated {
    /// The Rust.
    pub code: String,
    /// `file:line:col: ..` for each component tag the index could not
    /// resolve, so its props were not checked.
    pub unchecked: Vec<String>,
}

/// [`generate_with`], with every prop refusal and the unchecked tags.
///
/// # Errors
/// Every prop a tag passes that its component does not declare; or the
/// one refusal [`generate`] gives.
pub fn generate_checked(
    component: &Component,
    index: &PropsIndex,
    others: &OtherSheets,
) -> Result<Generated, Vec<CompileError>> {
    generate_checked_for(component, index, others, DomPath::Elements)
}

/// [`generate_checked`] for a crate naming the dom `dom`: below
/// `vapors-elements` no `Document` check is emitted (`known_dom`).
pub(crate) fn generate_checked_for(
    component: &Component,
    index: &PropsIndex,
    others: &OtherSheets,
    dom: DomPath,
) -> Result<Generated, Vec<CompileError>> {
    let (code, tags) = generated(component, Some(index), others, dom)?;
    if !tags.errors.is_empty() {
        return Err(tags.errors);
    }
    Ok(Generated {
        code,
        unchecked: tags.unchecked,
    })
}

fn generated(
    component: &Component,
    index: Option<&PropsIndex>,
    others: &OtherSheets,
    dom: DomPath,
) -> Result<(String, Checked), Vec<CompileError>> {
    let source = Source::new(&component.path, &component.text);
    let info = script::analyse(&source, component.script.as_ref(), component.site_name())
        .map_err(|err| vec![err])?;
    let analysis = crate::styles::analyse(component, &others.sheets).map_err(|refusal| {
        // the template's own refusal, worded for it, when codegen has one
        emit_template(component, &source, &info, (1, index, dom), (None, None))
            .map_or_else(|own| own, |_| vec![refusal])
    })?;
    let hashes = others.hashes_for(component);
    let own = component.style.as_ref().and(component.scope.as_deref());
    let styled = component.style.is_some();
    let mut winners = key_winners::Winners::new(&analysis, &hashes, (own, styled));
    winners.region_marks = region_select::marks(&component.template.children, &winners, &source);
    let passes = passes::Passes {
        component,
        source: &source,
        info: &info,
        index,
        dom,
        winners: &winners,
    };
    let mut emitter = passes.emit()?;
    names::check_generated(&source, &emitter.declared(), emitter.generated())
        .map_err(|err| vec![err])?;
    let tags = std::mem::take(&mut emitter.tags);
    let tags = Checked {
        errors: tags.errors,
        unchecked: tags.unchecked,
    };
    let mut keys = std::mem::take(&mut emitter.keys);
    let returned = shell::field_lists(&info).0;
    let instance = instance_emit::instance_code(
        component,
        &info,
        &emitter.instance_elements,
        (dom, &returned),
    );
    let mut body = emitter.finish();
    if let Some(code) = instance {
        keys.push(code.statics);
        body.insert_str(0, &code.branch);
    }
    let raw = shell::assemble(component, &info, &body, &keys);
    let formatted = format::format(&source, &raw).map_err(|err| vec![err])?;
    // A plain comment, not `//!`: the file is `include!`d into a module,
    // where inner attributes are not allowed.
    Ok((
        format!(
            "// Generated from `{}` by vapors-compiler; edit the .wisp, not this file.\n\n{formatted}",
            component.site_name()
        ),
        tags,
    ))
}
