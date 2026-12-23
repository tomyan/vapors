//! A child component tag mounts the child with a props struct built
//! from the attributes; a literal converts with `into`, an expression
//! is passed raw (a signal or memo binding converts with `into`), and `bind:name={signal}` passes the signal itself.
//! Expressions are evaluated into their own `let`s first, so the
//! allowance on the props literal covers only generated code. `class`,
//! `class:` and `style` style the component's anchor element instead
//! (`component_anchor`).

use super::allowances::Allowance;
use super::component_anchor::styles_anchor;
use super::element_class::is_class_directive;
use super::emit::{Emitter, Place};
use crate::CompileError;
use crate::ast::{AttrValue, ComponentTag, Node};

impl Emitter<'_> {
    pub fn emit_component(
        &mut self,
        tag: &ComponentTag,
        place: &Place,
    ) -> Result<(), CompileError> {
        if let Some(this) = tag
            .attributes
            .iter()
            .find(|attribute| attribute.name == "bind:this")
        {
            return Err(self.source.error(this.offset, format!(
                "`bind:this` binds an element's node, and <{}> is a component: bind an element inside the component, and pass the signal down as a prop",
                tag.name
            )));
        }
        let checked = self.check_props(tag);
        let generated = checked.is_some();
        let required = checked.unwrap_or_default();
        let last = tag.name.rsplit("::").next().unwrap_or(&tag.name);
        let var = self.fresh(&last.to_lowercase());
        self.reserve(&format!("{var}_props"));
        let mut fields = self.emit_prop_values(tag, &var)?;
        fields.extend(self.anchor_field(tag, &var)?);
        let outer = self.snippets.len();
        self.emit_list_snippets(&tag.children)?;
        for child in &tag.children {
            if let Node::Snippet(snippet) = child {
                fields.push(format!("{0}: {0}.clone(),", snippet.name));
            }
        }
        // the parser drops whitespace-only text, so `<Card> </Card>`
        // passes no children
        let rest: Vec<Node> = tag
            .children
            .iter()
            .filter(|child| !matches!(child, Node::Snippet(_)))
            .cloned()
            .collect();
        if !rest.is_empty() {
            fields.push(self.emit_children(&rest, &var)?);
        }
        self.snippets.truncate(outer);
        let fields = fields
            .iter()
            .map(|f| given(f, &required))
            .collect::<Vec<_>>();
        self.line(Allowance::NeedlessUpdate.attribute());
        self.line(format!("let {var}_props = {}Props {{", tag.name));
        self.indent(1);
        for field in fields {
            self.line(field);
        }
        self.line("..Default::default()");
        self.dedent(1);
        self.line("};");
        let binding = self.emit_mount(tag, &var, place, generated);
        self.emit_anchor_toggles(tag, &binding, &var)
    }

    /// `let {var}_{prop} = expr;` for each expression attribute; returns
    /// the props struct's field lines.
    fn emit_prop_values(
        &mut self,
        tag: &ComponentTag,
        var: &str,
    ) -> Result<Vec<String>, CompileError> {
        let mut fields = Vec::new();
        let props = tag.attributes.iter().filter(|a| !styles_anchor(a));
        for attribute in props {
            let name = super::tag_props::prop_name(attribute);
            let value = match &attribute.value {
                AttrValue::Literal(value) => format!("{value:?}.into()"),
                AttrValue::Expr(expr) => {
                    let local = format!("{var}_{name}");
                    self.reserve(&local);
                    self.emit_prop_let(&local, expr, attribute.name.starts_with("bind:"))?;
                    local
                }
            };
            fields.push(format!("{name}: {value},"));
        }
        Ok(fields)
    }

    /// Mounts the component; returns the binding that holds it.
    /// `generated`: the tag is a `.wisp` component of this directory,
    /// whose mount is generic over `D` (`mount_path`).
    fn emit_mount(
        &mut self,
        tag: &ComponentTag,
        var: &str,
        place: &Place,
        generated: bool,
    ) -> String {
        // the anchor toggles read the binding after the mount
        let read = place.roots || tag.attributes.iter().any(is_class_directive);
        let binding = if read {
            var.to_string()
        } else {
            format!("_{var}")
        };
        let mount = self.mount_path(&tag.name, generated);
        self.line(format!(
            "let {binding} = {mount}(dom, {}, {}, {var}_props).owned_by_parent();",
            place.parent,
            place.before()
        ));
        if place.roots {
            self.line(format!(
                "roots.extend({var}.root_entries().iter().cloned());"
            ));
        }
        binding
    }
}

impl Emitter<'_> {
    /// What the mount calls: `Name::mount_before`, or inside a snippet,
    /// where `dom` is `dyn Dom`, `Name::mount_before::<dyn Dom>` for a
    /// generated component: left to inference, rustc takes the enclosing
    /// mount's `D` for the child's from its `where Rc<RefCell<D>>: DynDom`
    /// clause. RELAXED: a component the compiler cannot see (another
    /// crate's) keeps the plain call, since a hand-written mount (the
    /// scene tags' `&impl DynDom`) takes no type argument; a generated
    /// one of another crate inside a snippet still fails in rustc. The
    /// compiler reading another crate's components retires this.
    fn mount_path(&self, name: &str, generated: bool) -> String {
        if generated && self.dom_type == super::dom_type::DomType::Dyn {
            format!("{name}::mount_before::<dyn Dom>")
        } else {
            format!("{name}::mount_before")
        }
    }
}

/// A props field line `name: value,` wrapped as `Required::Given(value)`
/// when `name` is a required prop of the component.
fn given(field: &str, required: &[String]) -> String {
    let wrapped = field
        .split_once(": ")
        .filter(|(name, _)| required.iter().any(|r| r == name));
    match wrapped {
        Some((name, value)) => {
            let value = value.trim_end().trim_end_matches(',');
            format!("{name}: Required::Given({value}),")
        }
        None => field.to_owned(),
    }
}

impl Emitter<'_> {
    /// `let local = expr;`, with `.into()` for a signal or memo binding,
    /// so a prop typed `ReadSignal<T>` takes it. `bind:` passes the
    /// signal itself: it is a grant of write access.
    fn emit_prop_let(
        &mut self,
        local: &str,
        expr: &crate::ast::Expr,
        bound: bool,
    ) -> Result<(), CompileError> {
        let value = self.prop_value(expr)?;
        let converts = !bound
            && self
                .script
                .unwrappable
                .iter()
                .any(|name| *name == value.trim());
        if converts {
            self.line(Allowance::UselessConversion.attribute());
            self.line(format!("let {local} = {}.into();", value.trim()));
        } else {
            self.line(format!("let {local} = {value};"));
        }
        Ok(())
    }

    /// An attribute's value as Rust: a local snippet named alone is
    /// cloned, so passing it as a prop leaves it for later renders
    /// (review-v66b); a snippet is an `Rc`, so the clone is cheap.
    fn prop_value(&self, expr: &crate::ast::Expr) -> Result<String, CompileError> {
        let code = self.raw(expr)?;
        let name = code.trim();
        if self.snippets.iter().any(|snippet| snippet.name == name) {
            return Ok(format!("{name}.clone()"));
        }
        Ok(code)
    }
}
