// SPDX-License-Identifier: MIT OR Apache-2.0

use super::{Composition, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Maximum number of occurrences along a path, including the root.
pub const DEPTH: usize = 32;
/// Maximum expanded occurrences per resolution, including repeated references.
pub const OCCURRENCES: usize = 256;

/// A named configuration, not a subclass. Targets a definition directly.
#[derive(Clone, Debug)]
pub struct Variant<'a> {
  /// Unique name among both definitions and variants.
  pub name: &'a str,
  /// Original definition name.
  pub definition: &'a str,
  /// Overrides to its defaults.
  pub values: Vec<(&'a str, Value<'a>)>,
}

/// Argument for a nested occurrence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Binding<'a> {
  /// Use the supplied value.
  Literal(Value<'a>),
  /// Forward a resolved parent parameter.
  From(&'a str),
}

/// One named use of a child definition or variant.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Part<'a> {
  /// Local name, distinct from siblings and rules.
  pub name: &'a str,
  /// Definition or variant.
  pub target: &'a str,
  /// Child parameter to parent parameter or literal.
  pub arguments: Vec<(&'a str, Binding<'a>)>,
  /// Child role to parent role.
  pub roles: Vec<(&'a str, &'a str)>,
  /// Sibling parts or local rules that must complete first.
  pub after: Vec<&'a str>,
}

/// An individual authoring instance, not a live ECS handle.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Instance<'a> {
  /// Diagnostic root name.
  pub name: &'a str,
  /// Definition or variant.
  pub target: &'a str,
  /// Overrides confined to this instance.
  pub values: Vec<(&'a str, Value<'a>)>,
  /// Root role to concrete participant name. Aliases are allowed.
  pub roles: Vec<(&'a str, &'a str)>,
}

/// A single fully bound use. Paths are diagnostic labels, not persistent IDs.
#[derive(Debug)]
pub struct Resolved<'a> {
  /// Occurrence path from the root.
  pub path: String,
  /// Shared immutable original.
  pub definition: &'a Composition<'a>,
  /// Final typed parameter values.
  pub values: BTreeMap<&'a str, Value<'a>>,
  /// Local roles mapped to root participants.
  pub roles: BTreeMap<&'a str, &'a str>,
  /// Independent nested occurrences in declaration order.
  pub children: Vec<Resolved<'a>>,
}

/// First failure in deterministic traversal order, with its local subject.
#[derive(Debug, Eq, PartialEq)]
pub struct Diagnostic {
  /// Definition or occurrence path.
  pub path: String,
  /// Stable category, independent of the offending name.
  pub reason: &'static str,
  /// Offending name or detail.
  pub subject: String,
}

pub(crate) fn error(path: &str, reason: &'static str, subject: &str) -> Diagnostic {
  Diagnostic { path: path.into(), reason, subject: subject.into() }
}

pub(crate) fn unique<'a>(path: &str, names: impl IntoIterator<Item = &'a str>) -> Result<(), Diagnostic> {
  let mut seen = BTreeSet::new();
  for name in names {
    if name.trim().is_empty() || name.contains('/') { return Err(error(path, "invalid name", name)); }
    if !seen.insert(name) { return Err(error(path, "duplicate name", name)); }
  }
  Ok(())
}

/// Expand only the selected tree. No ambient bindings, partial results or
/// mutation of definitions. Values take precedence: instance, variant, default.
pub fn resolve<'a>(definitions: &'a [Composition<'a>], variants: &'a [Variant<'a>], root: &Instance<'a>)
  -> Result<Resolved<'a>, Diagnostic>
{
  unique("definitions", definitions.iter().map(|d| d.name).chain(variants.iter().map(|v| v.name)))?;
  unique("instance", [root.name])?;
  let mut resolver = Resolver { definitions, variants, stack: Vec::new(), remaining: OCCURRENCES };
  resolver.expand(root.name.into(), root)
}

struct Resolver<'a> {
  definitions: &'a [Composition<'a>],
  variants: &'a [Variant<'a>],
  stack: Vec<&'a str>,
  remaining: usize,
}

impl<'a> Resolver<'a> {
  fn expand(&mut self, path: String, instance: &Instance<'a>) -> Result<Resolved<'a>, Diagnostic> {
    let variant = self.variants.iter().find(|v| v.name == instance.target);
    let name = variant.map_or(instance.target, |v| v.definition);
    let def = self.definitions.iter().find(|d| d.name == name)
      .ok_or_else(|| error(&path, "unknown definition", name))?;
    if self.stack.contains(&name) { return Err(error(&path, "composition cycle", name)); }
    if self.stack.len() == DEPTH { return Err(error(&path, "depth limit", name)); }
    if self.remaining == 0 { return Err(error(&path, "occurrence limit", name)); }
    self.remaining -= 1;
    self.stack.push(name);
    unique(&path, def.parts.iter().map(|p| p.name).chain(def.rules.iter().map(|r| r.name)))?;
    unique(&path, def.parameters.iter().map(|p| p.name))?;
    let mut values = BTreeMap::new();
    for p in &def.parameters {
      if !p.domain.valid() { return Err(error(&path, "invalid domain", p.name)); }
      if let Some(value) = p.default {
        if !p.domain.accepts(value) { return Err(error(&path, "invalid default", p.name)); }
        values.insert(p.name, value);
      }
    }
    for supplied in variant.iter().map(|v| &v.values).chain([&instance.values]) {
      unique(&path, supplied.iter().map(|b| b.0))?;
      for &(key, value) in supplied {
        let p = def.parameters.iter().find(|p| p.name == key)
          .ok_or_else(|| error(&path, "unknown parameter", key))?;
        if !p.domain.accepts(value) { return Err(error(&path, "invalid value", key)); }
        values.insert(key, value);
      }
    }
    for p in &def.parameters {
      if !values.contains_key(p.name) { return Err(error(&path, "missing parameter", p.name)); }
    }
    unique(&path, def.roles.iter().copied())?;
    unique(&path, instance.roles.iter().map(|b| b.0))?;
    let mut roles = BTreeMap::new();
    for &(role, participant) in &instance.roles {
      if !def.roles.contains(&role) { return Err(error(&path, "unknown role", role)); }
      unique(&path, [participant])?;
      roles.insert(role, participant);
    }
    for role in &def.roles {
      if !roles.contains_key(role) { return Err(error(&path, "missing role", role)); }
    }
    let mut children = Vec::new();
    for part in &def.parts {
      let child = format!("{path}/{}", part.name);
      let mut next = Instance { name: part.name, target: part.target, ..Instance::default() };
      for &(key, binding) in &part.arguments {
        let value = match binding {
          Binding::Literal(v) => v,
          Binding::From(k) => *values.get(k).ok_or_else(|| error(&child, "unknown parent parameter", k))?,
        };
        next.values.push((key, value));
      }
      for &(key, parent) in &part.roles {
        let who = *roles.get(parent).ok_or_else(|| error(&child, "unknown parent role", parent))?;
        next.roles.push((key, who));
      }
      children.push(self.expand(child, &next)?);
    }
    self.stack.pop();
    Ok(Resolved { path, definition: def, values, roles, children })
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{Domain, Parameter, Value::Number};

  #[test]
  fn nested_overrides_are_local_and_forwarded() {
    let amount = Parameter { name: "amount", domain: Domain::Range(1, 20), default: Some(Number(1)) };
    let child = Composition { name: "upgrade", roles: vec!["recipient"], parameters: vec![amount.clone()], ..Default::default() };
    let part = Part { name: "touch", target: "upgrade", arguments: vec![("amount", Binding::From("amount"))],
      roles: vec![("recipient", "actor")], ..Default::default() };
    let defs = [child, Composition { name: "pickup", roles: vec!["actor"], parameters: vec![amount], parts: vec![part], ..Default::default() }];
    let variants = [Variant { name: "red", definition: "pickup", values: vec![("amount", Number(10))] }];
    let mut root = Instance { name: "cave", target: "red", roles: vec![("actor", "player")], ..Default::default() };
    for n in [10, 20, 10] {
      root.values = if n == 20 { vec![("amount", Number(n))] } else { vec![] };
      let tree = resolve(&defs, &variants, &root).unwrap();
      assert_eq!(tree.children[0].values["amount"], Number(n));
      assert_eq!(tree.children[0].roles["recipient"], "player");
    }
    root.values.push(("amount", Number(21)));
    assert_eq!(resolve(&defs, &variants, &root).unwrap_err(), error("cave", "invalid value", "amount"));
  }

  #[test]
  fn recursion_is_rejected_even_through_variants() {
    let defs = [Composition { name: "loop", parts: vec![Part { name: "again", target: "alias", ..Default::default() }], ..Default::default() }];
    let variants = [Variant { name: "alias", definition: "loop", values: vec![] }];
    let root = Instance { name: "root", target: "loop", ..Default::default() };
    assert_eq!(resolve(&defs, &variants, &root).unwrap_err(), error("root/again", "composition cycle", "loop"));
  }
}
