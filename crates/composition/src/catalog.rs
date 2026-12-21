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
  /// Alternative search terms, never binding names.
  pub aliases: Vec<&'a str>,
}

impl<'a> Entry<'a> {
  /// Describe a reusable definition without assuming any implementation support.
  pub fn new(scope: &'a str, definition: &'a Composition<'a>) -> Self {
    Self { scope, definition, kind: Kind::Composition, aliases: vec![] }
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
