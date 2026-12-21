// SPDX-License-Identifier: MIT OR Apache-2.0
//! Disposable, read-only indexes over explicitly authorized authoring inputs.
//! Neither a persistence format nor a source of host permissions.
use super::*;
use std::collections::BTreeMap;

/// Local (scope, definition name), not a permanent identifier.
pub type Key<'a> = (&'a str, &'a str);

/// Search category. Primitives use a Composition contract describing their interface.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum Kind {
  /// Preferred unit of reuse.
  #[default]
  Composition,
  /// Per-entity data.
  Component,
  /// Reviewed executable primitive.
  System,
  /// Shared state.
  Resource,
  /// Gameplay signal.
  Event,
  /// Declarative behavior.
  Rule,
}

/// Metadata beside the authoritative contract. The index never clones game content.
#[derive(Clone, Debug)]
pub struct Entry<'a> {
  /// Authorized collection.
  pub scope: &'a str,
  /// Original, inspectable definition.
  pub definition: &'a Composition<'a>,
  /// Category for discovery.
  pub kind: Kind,
  /// Author-supplied promises, not runtime permissions.
  pub claims: Claims<'a>,
  /// Alternative search terms, never binding names.
  pub aliases: Vec<&'a str>,
}

impl<'a> Entry<'a> {
  /// Describe a reusable definition without assuming any implementation support.
  pub fn new(scope: &'a str, definition: &'a Composition<'a>) -> Self {
    Self { scope, definition, kind: Kind::Composition, claims: Claims::default(), aliases: vec![] }
  }

  /// Scope-qualified lookup key.
  pub fn key(&self) -> Key<'a> { (self.scope, self.definition.name) }
}

/// Immutable view. The trusted host, never the search query, supplies scope grants.
#[derive(Debug)]
pub struct Catalog<'a> {
  entries: BTreeMap<Key<'a>, &'a Entry<'a>>,
}

impl<'a> Catalog<'a> {
  /// Filter before validation so even malformed hidden entries produce no diagnostics.
  /// Rebuild after changing inputs. Reject the entire view on a visible collision.
  pub fn build(entries: &'a [Entry<'a>], grants: &[&str]) -> Result<Self, Diagnostic> {
    unique("scopes", grants.iter().copied())?;
    let mut visible = BTreeMap::new();
    for entry in entries.iter().filter(|e| grants.contains(&e.scope)) {
      let name = entry.definition.name;
      unique(entry.scope, [name])?;
      unique(name, entry.aliases.iter().copied())?;
      if entry.definition.intent.trim().is_empty() { return Err(error(entry.scope, "missing intent", name)); }
      entry.check_claims()?;
      if visible.insert(entry.key(), entry).is_some() { return Err(error(entry.scope, "duplicate entry", name)); }
    }
    Ok(Self { entries: visible })
  }

  /// Hidden and missing definitions are indistinguishable.
  pub fn inspect(&self, key: Key<'_>) -> Option<&'a Entry<'a>> { self.entries.get(&key).copied() }

  /// Never resolve a collision by registration order.
  pub fn named(&self, name: &str) -> Result<&'a Entry<'a>, Diagnostic> {
    let mut matches = self.entries.values().filter(|e| e.definition.name == name);
    let found = matches.next().ok_or_else(|| error("catalog", "unknown entry", name))?;
    if matches.next().is_some() { return Err(error("catalog", "ambiguous entry", name)); }
    Ok(found)
  }
}

#[cfg(test)]
mod registration {
  use super::*;
  #[test]
  fn visibility_precedes_validation_and_lookup() {
    let def = Composition { name: "run", intent: "move", ..Default::default() };
    let mut entries = [Entry::new("game", &def), Entry::new("shared", &def)];
    entries[1].kind = Kind::System;
    let view = Catalog::build(&entries, &["game"]).unwrap();
    assert!(view.inspect(("shared", "run")).is_none());
    assert_eq!(view.named("run").unwrap().kind, Kind::Composition);
    let both = Catalog::build(&entries, &["shared", "game"]).unwrap();
    assert_eq!(both.named("run").unwrap_err(), error("catalog", "ambiguous entry", "run"));
    assert_eq!(both.inspect(("shared", "run")).unwrap().kind, Kind::System);
    entries[1].scope = "game";
    assert_eq!(Catalog::build(&entries, &["game"]).unwrap_err(), error("game", "duplicate entry", "run"));
    assert_eq!(Catalog::build(&entries, &[]).unwrap().named("run").unwrap_err(), error("catalog", "unknown entry", "run"));
  }
}

/// Supported compiled gameplay targets, independent of the authoring host.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Target {
  /// Native HOS implementation.
  Native,
  /// Frea-compatible compiled implementation.
  Wasm,
}

/// Explicit facts applying across the entire declared parameter domain.
/// Narrower promises require separate contracts; prose is never interpreted.
#[derive(Clone, Debug, Default)]
pub struct Claims<'a> {
  /// Searchable behavior categories.
  pub capabilities: Vec<&'a str>,
  /// Observable guarantees, not inferred from names.
  pub effects: Vec<&'a str>,
  /// Effects that cannot coexist with this behavior.
  pub excludes: Vec<&'a str>,
  /// Host permissions required, never granted by this entry.
  pub permissions: Vec<&'a str>,
  /// Supported targets. Empty means no declared support.
  pub targets: Vec<Target>,
  /// Declared deterministic behavior, subject to independent review.
  pub deterministic: bool,
  /// Estimated exclusive executable bytes, once per selected definition.
  pub code_bytes: Option<u64>,
  /// Explicit cross-scope imports: (source scope, direct part target).
  /// Other parts bind only within the declaring scope.
  pub imports: Vec<Key<'a>>,
  /// Positive examples for human inspection.
  pub examples: Vec<&'a str>,
  /// Similar requests that do not match.
  pub counterexamples: Vec<&'a str>,
  /// Source and terms reference for reviewers, not a license grant.
  pub origin: &'a str,
}

impl Entry<'_> {
  fn check_claims(&self) -> Result<(), Diagnostic> {
    let d = self.definition;
    let c = &self.claims;
    for labels in [&c.capabilities, &c.effects, &c.excludes, &c.permissions] {
      unique(d.name, labels.iter().copied())?;
    }
    unique(d.name, c.imports.iter().map(|k| k.1))?;
    for &(scope, name) in &c.imports {
      unique(d.name, [scope])?;
      if !d.parts.iter().any(|p| p.target == name) { return Err(error(d.name, "unused import", name)); }
    }
    for effect in &c.effects {
      if c.excludes.contains(effect) { return Err(error(d.name, "contradictory effect", effect)); }
    }
    unique(d.name, d.parameters.iter().map(|p| p.name))?;
    for p in &d.parameters {
      if !p.domain.valid() { return Err(error(d.name, "invalid domain", p.name)); }
      if p.default.is_some_and(|v| !p.domain.accepts(v)) { return Err(error(d.name, "invalid default", p.name)); }
    }
    Ok(())
  }
}

#[test]
fn contradictory_claims_and_bad_defaults_cannot_enter_the_index() {
  let mut def = Composition { name: "heal", intent: "restore hp", ..Default::default() };
  let mut e = Entry::new("game", &def);
  e.claims.effects.push("restore");
  e.claims.excludes.push("restore");
  assert_eq!(Catalog::build(&[e], &["game"]).unwrap_err(), error("heal", "contradictory effect", "restore"));
  def.parameters.push(Parameter { name: "amount", domain: Domain::Range(1, 5), default: Some(Value::Number(6)) });
  assert_eq!(Catalog::build(&[Entry::new("game", &def)], &["game"]).unwrap_err(), error("heal", "invalid default", "amount"));
}
