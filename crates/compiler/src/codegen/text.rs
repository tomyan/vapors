//! Text runs: a literal is one text node created once; a `{expr}` hole
//! is a text node of its own with an effect that re-sets exactly it,
//! when its text differs from the node's (`Dom::set_text_if_changed`).
//!
//! A hole whose text cannot change after mount sets it once, with no
//! effect (E544, A225 Rule B): its expression is a bare name that does
//! not read as a signal here and names no snippet, the mount's Dom is
//! `Document` (`known_dom`), and rustc finds the name's type sealed
//! (`vapors_dom::text_hole`). Each condition the compiler or rustc
//! cannot show keeps the effect, emitted exactly as before.

use super::allowances::{Allowance, shown_text};
use super::dom_type::DomType;
use super::emit::{Emitter, Place};
use super::known_dom::KNOWN_DOM;
use super::syn_map::parse_expr;
use super::unwrap::single_ident;
use crate::CompileError;
use crate::ast::{Expr, Part, Text};
use crate::build::{DomPath, GENERATED_DOM as DOM};

/// How a text hole that may be set once opens its direct branch, by
/// which `allowances.rs` finds one in a mount.
pub(super) const SET_ONCE_BRANCH: &str = ".text_is_sealed() {";

impl Emitter<'_> {
    pub fn emit_text(&mut self, text: &Text, place: &Place) -> Result<(), CompileError> {
        for part in &text.parts {
            match part {
                Part::Literal(value) => {
                    let var = self.fresh("text");
                    self.line(format!(
                        "let {var} = dom.borrow_mut().create_text({value:?});"
                    ));
                    self.attach(&var, place);
                }
                Part::Expr(expr) => self.emit_hole(expr, place)?,
            }
        }
        Ok(())
    }

    fn emit_hole(&mut self, expr: &Expr, place: &Place) -> Result<(), CompileError> {
        let stem = match identifier(&expr.code) {
            Some(name) => format!("{name}_text"),
            None => "text".to_string(),
        };
        let var = self.fresh(&stem);
        self.line(format!("let {var} = dom.borrow_mut().create_text(\"\");"));
        self.attach(&var, place);
        let parsed = parse_expr(self.source, expr)?;
        let name = self.invariant_name(&parsed);
        let value = self.unwrapped_parsed(parsed);
        let clones = self.clones_for(&[expr])?;
        let mut body = shown_text(&value).to_vec();
        body.push(format!(
            "dom.borrow_mut().set_text_if_changed({var}, &value);"
        ));
        match name {
            Some(name) => self.emit_sealed_or_effect(&name, &clones, &body),
            None => self.emit_effect(&clones, &body),
        }
        Ok(())
    }

    /// The hole's name when it may be set once: a bare single-segment
    /// name that reads as no signal and names no snippet here, in a
    /// builder whose Dom is the component's `D`, in a crate that can
    /// name `Document` (not below `vapors-elements`).
    fn invariant_name(&self, parsed: &syn::Expr) -> Option<String> {
        let generic = self.dom_type == DomType::Generic;
        if !generic || self.dom_path != DomPath::Elements {
            return None;
        }
        let name = single_ident(parsed)?.to_string();
        let snippet = self.snippets.iter().any(|snippet| snippet.name == name);
        let reactive = self.unwrappable().contains(&name);
        (!snippet && !reactive).then_some(name)
    }

    /// `body` run once, directly, on `Document` when rustc finds
    /// `name`'s type sealed; otherwise, and on any other Dom, the effect.
    fn emit_sealed_or_effect(&mut self, name: &str, clones: &[String], body: &[String]) {
        self.line(format!("if {KNOWN_DOM} {{"));
        self.indent(1);
        self.line(Allowance::SealedProbe.attribute());
        self.line(format!(
            "use {DOM}::text_hole::{{Sealed as _, ViaEffect as _}};"
        ));
        let hole = self.fresh("hole");
        self.line(format!("let {hole} = &{DOM}::text_hole::Hole(&{name});"));
        self.line(format!("if {hole}{SET_ONCE_BRANCH}"));
        self.indent(1);
        // the scope's one dom clone, where its first hole effect was,
        // inside the batch as that effect's first run was
        let mut direct = vec![format!("{DOM}::kept_dom::keep(dom);")];
        direct.extend_from_slice(body);
        self.emit_batched(&direct);
        self.dedent(1);
        self.line("} else {");
        self.emit_effect_indented(clones, body);
        self.line("}");
        self.dedent(1);
        self.line("} else {");
        self.emit_effect_indented(clones, body);
        self.line("}");
    }

    fn emit_effect_indented(&mut self, clones: &[String], body: &[String]) {
        self.indent(1);
        self.emit_effect(clones, body);
        self.dedent(1);
    }

    /// `{ let dom = Rc::clone(dom); clones; Effect::new(move || { body }); }`
    pub fn emit_effect(&mut self, clones: &[String], body: &[String]) {
        self.line("{");
        self.indent(1);
        self.line("let dom = Rc::clone(dom);");
        self.emit_clones(clones);
        self.line("Effect::new(move || {");
        self.indent(1);
        for line in body {
            self.line(line);
        }
        self.dedent(1);
        self.line("});");
        self.dedent(1);
        self.line("}");
    }

    /// `body` inside `batch`, as `Effect::new` runs an effect's first
    /// run: at a top-level mount the batch's end flushes effects a caught
    /// panic left scheduled, at the place the effect would flush them;
    /// inside an outer batch or a flush it runs nothing.
    fn emit_batched(&mut self, body: &[String]) {
        self.line("vapors_signals::batch(|| {");
        self.indent(1);
        for line in body {
            self.line(line);
        }
        self.dedent(1);
        self.line("});");
    }
}

/// The name when the code is a bare identifier.
fn identifier(code: &str) -> Option<&str> {
    let mut chars = code.chars();
    let first = chars.next()?;
    let is_identifier =
        (first.is_alphabetic() || first == '_') && chars.all(|c| c.is_alphanumeric() || c == '_');
    is_identifier.then_some(code)
}
