// SPDX-License-Identifier: MIT OR Apache-2.0
//! Assemble explicit modules and revalidate the selected, pinned Rust contracts.
use crate::{
  identity::{Id, indexes},
  locking::{Lock, Package},
  source::Document,
  *,
};
use std::collections::{BTreeMap, BTreeSet};

/// Owned configuration, never executable source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Scalar {
  /// Signed integer in contract units.
  Number(i64),
  /// Boolean setting.
  Flag(bool),
  /// Named alternative.
  Choice(String),
}
impl From<Value<'_>> for Scalar {
  fn from(v: Value<'_>) -> Self {
    match v {
      Value::Number(n) => Self::Number(n),
      Value::Flag(b) => Self::Flag(b),
      Value::Choice(s) => Self::Choice(s.into()),
    }
  }
}
impl Scalar {
  /// Borrow for Phase 24 domain validation.
  pub fn value(&self) -> Value<'_> {
    match self {
      Self::Number(n) => Value::Number(*n),
      Self::Flag(b) => Value::Flag(*b),
      Self::Choice(s) => Value::Choice(s),
    }
  }
}

/// A selected top-level use. Nested behavior is fixed by pinned contracts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Occurrence {
  /// Durable occurrence identity.
  pub id: Id,
  /// Named configuration, if any.
  pub variant: Option<Id>,
  /// Direct contract identity.
  pub package: Id,
  /// Resolved typed configuration including defaults after validation.
  pub values: BTreeMap<String, Scalar>,
  /// Role to participant.
  pub roles: BTreeMap<String, String>,
}

/// Canonical target-independent requirements. Structural checks alone do not authorize execution.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Game {
  /// Stable game identity.
  pub id: Id,
  /// Logical ticks per second.
  pub tick: u32,
  /// Exact dependency closure.
  pub lock: Lock,
  /// Independent roots in identity order.
  pub occurrences: Vec<Occurrence>,
  /// Declared total occurrence cost.
  pub cost: Cost,
  /// Validated rule paths in semantic order, not sorted alphabetically.
  pub order: Vec<String>,
}

/// Host-provided, reviewed binding. The provider is responsible for immutable revision labels.
pub struct Contract<'a> {
  /// Exact source and implementation pins.
  pub package: Package,
  /// Corresponding reviewed declaration.
  pub definition: &'a Composition<'a>,
}

/// Source labels remain outside the binary. Values are (module, section).
#[derive(Debug)]
pub struct Project {
  /// Source mapping indexed by durable identity.
  pub locations: BTreeMap<Id, (String, String)>,
  id: Id,
  tick: u32,
  uses: Vec<Occurrence>,
  variants: BTreeMap<Id, (Id, BTreeMap<String, Scalar>)>,
}

fn text<'a>(doc: &'a Document, section: &str, key: &str) -> Result<&'a str, &'static str> {
  match doc.get(section, key) {
    Some(Value::Choice(s)) if !s.trim().is_empty() => Ok(s),
    _ => Err("expected nonempty string"),
  }
}

impl Project {
  /// Read only the named root and its direct, explicit module labels from a trusted map.
  /// No paths are opened. The root implicitly combines all declared instances.
  pub fn read(root: &str, modules: &BTreeMap<&str, Document>) -> Result<Self, &'static str> {
    let game = modules.get(root).ok_or("missing root")?;
    if game.get("game", "format") != Some(Value::Number(1)) {
      return Err("unsupported source version");
    }
    let id = text(game, "game", "id")?.parse()?;
    let tick = match game.get("game", "tick") {
      Some(Value::Number(n)) if (1..=u32::MAX as i64).contains(&n) => n as u32,
      _ => return Err("invalid tick rate"),
    };
    let mut selected = BTreeSet::from([root]);
    for key in game.keys("game") {
      if key.starts_with("include.") {
        if !selected.insert(text(game, "game", key)?) {
          return Err("duplicate module");
        }
        if selected.len() > 256 {
          return Err("module limit");
        }
      } else if !matches!(key, "format" | "id" | "tick") {
        return Err("unknown game key");
      }
    }
    let mut locations = BTreeMap::from([(id, (root.to_string(), "game".into()))]);
    let mut variants = BTreeMap::new();
    let mut uses = vec![];
    for path in selected {
      let doc = modules.get(path).ok_or("missing module")?;
      for section in doc.sections() {
        if section == "game" {
          if path != root {
            return Err("multiple game roots");
          }
          continue;
        }
        let key: Id = text(doc, section, "id")?.parse()?;
        if locations.insert(key, (path.into(), section.into())).is_some() {
          return Err("identity collision");
        }
        let mut values = BTreeMap::new();
        let mut roles = BTreeMap::new();
        for field in doc.keys(section) {
          if let Some(name) = field.strip_prefix("value.") {
            values.insert(name.to_string(), Scalar::from(doc.get(section, field).ok_or("missing field")?));
          } else if let Some(name) = field.strip_prefix("role.") {
            roles.insert(name.to_string(), text(doc, section, field)?.to_string());
          } else if !matches!(field, "id" | "package" | "variant") {
            return Err("unknown binding key");
          }
        }
        if values.len() > 256 || roles.len() > 256 {
          return Err("binding limit");
        }
        let package =
          doc.get(section, "package").map(|_| text(doc, section, "package")?.parse::<Id>()).transpose()?;
        let variant =
          doc.get(section, "variant").map(|_| text(doc, section, "variant")?.parse::<Id>()).transpose()?;
        if section.starts_with("variant ") {
          if variant.is_some() || !roles.is_empty() {
            return Err("invalid variant");
          }
          variants.insert(key, (package.ok_or("missing package")?, values));
        } else {
          if package.is_some() == variant.is_some() {
            return Err("expected one target");
          }
          uses.push(Occurrence {
            id: key,
            variant,
            package: package.or(variant).ok_or("missing target")?,
            values,
            roles,
          });
          if uses.len() >= OCCURRENCES {
            return Err("occurrence limit");
          }
        }
      }
    }
    if uses.is_empty() {
      return Err("empty game");
    }
    uses.sort_by_key(|item| item.id);
    for item in &mut uses {
      if let Some(v) = item.variant {
        let (package, defaults) = variants.get(&v).ok_or("unknown variant")?;
        item.package = *package;
        for (key, value) in defaults {
          item.values.entry(key.clone()).or_insert_with(|| value.clone());
        }
      }
      if locations.contains_key(&item.package) {
        return Err("identity collision");
      }
    }
    let selected: BTreeSet<_> = uses.iter().filter_map(|item| item.variant).collect();
    variants.retain(|key, _| selected.contains(key));
    Ok(Self { locations, id, tick, uses, variants })
  }

  /// Direct roots for explicit lock resolution or update.
  pub fn roots(&self) -> Vec<Id> {
    roots(&self.uses)
  }

  /// Build only against an accepted lock. Never update the lock implicitly.
  pub fn build(
    &self,
    lock: &Lock,
    contracts: &[Contract<'_>],
    env: &Environment<'_>,
  ) -> Result<Game, &'static str> {
    if lock.packages().any(|p| self.locations.contains_key(&p.id)) {
      return Err("identity collision");
    }
    let mut game = Game {
      id: self.id,
      tick: self.tick,
      lock: lock.clone(),
      occurrences: self.uses.clone(),
      cost: Cost::default(),
      order: vec![],
    };
    game.resolve(contracts, env)?;
    // Merged bindings alone cannot reveal invalid values hidden by overrides.
    for (package, defaults) in self.variants.values() {
      let contract = contracts.iter().find(|c| c.package.id == *package).ok_or("missing package")?;
      for (key, value) in defaults {
        let parameter =
          contract.definition.parameters.iter().find(|p| p.name == key).ok_or("unknown parameter")?;
        if !parameter.domain.accepts(value.value()) {
          return Err("invalid variant value");
        }
      }
    }
    game.check()?;
    Ok(game)
  }
}

fn roots(uses: &[Occurrence]) -> Vec<Id> {
  uses.iter().map(|item| item.package).collect::<BTreeSet<_>>().into_iter().collect()
}

impl Game {
  /// Validate structural invariants without assuming trusted executable support.
  pub fn check(&self) -> Result<(), &'static str> {
    if self.tick == 0 {
      return Err("invalid tick rate");
    }
    if self.occurrences.is_empty() || self.occurrences.len() >= OCCURRENCES {
      return Err("occurrence limit");
    }
    if self.occurrences.windows(2).any(|w| w[0].id >= w[1].id) {
      return Err("occurrence order");
    }
    let mut variants = BTreeMap::new();
    for item in &self.occurrences {
      if let Some(v) = item.variant
        && variants.insert(v, item.package).is_some_and(|id| id != item.package)
      {
        return Err("inconsistent variant");
      }
      if item.values.len() > 256 || item.roles.len() > 256 {
        return Err("binding limit");
      }
      for name in item.values.keys().chain(item.roles.keys()).chain(item.roles.values()) {
        if name.trim().is_empty() || name.contains('/') || name.chars().any(char::is_control) {
          return Err("invalid binding");
        }
      }
    }
    indexes(
      std::iter::once(self.id)
        .chain(variants.into_keys())
        .chain(self.occurrences.iter().map(|o| o.id))
        .chain(self.lock.packages().map(|p| p.id)),
    )?;
    self.lock.verify(&roots(&self.occurrences), &self.lock.packages().cloned().collect::<Vec<_>>())?;
    if self.order.len() > 65536 {
      return Err("order limit");
    }
    let mut seen = BTreeSet::new();
    for path in &self.order {
      let mut fields = path.split('/');
      if fields.next() != Some("game") || !seen.insert(path) {
        return Err("invalid rule path");
      }
      let id: Id = fields.next().ok_or("missing rule root")?.parse()?;
      if self.occurrences.binary_search_by_key(&id, |o| o.id).is_err()
        || fields.clone().next().is_none()
        || fields.any(|s| s.trim().is_empty())
      {
        return Err("invalid rule root");
      }
    }
    Ok(())
  }

  /// Recompute order, costs and bindings from pinned, trusted contracts. The
  /// caller must also compare against the accepted project before executing.
  pub fn verify(&self, contracts: &[Contract<'_>], env: &Environment<'_>) -> Result<(), &'static str> {
    self.check()?;
    let mut expected = self.clone();
    expected.resolve(contracts, env)?;
    if expected != *self {
      return Err("requirements mismatch");
    }
    Ok(())
  }

  fn resolve(&mut self, contracts: &[Contract<'_>], env: &Environment<'_>) -> Result<(), &'static str> {
    let available: Vec<_> = contracts.iter().map(|c| c.package.clone()).collect();
    self.lock.verify(&roots(&self.occurrences), &available)?;
    let registry: BTreeMap<_, _> = contracts.iter().map(|c| (c.package.id, c.definition)).collect();
    let mut defs = vec![];
    let mut names = BTreeMap::new();
    for package in self.lock.packages() {
      let d = registry[&package.id];
      if names.insert(d.name, package.id).is_some() {
        return Err("ambiguous contract name");
      }
      defs.push(d.clone());
    }
    for package in self.lock.packages() {
      let d = registry[&package.id];
      for part in &d.parts {
        if !names.get(part.target).is_some_and(|id| package.dependencies.contains(id)) {
          return Err("unpinned part");
        }
      }
    }
    let labels: Vec<_> = self.occurrences.iter().map(|o| o.id.to_string()).collect();
    let mut root_name = String::from("game");
    while names.contains_key(root_name.as_str()) {
      root_name.push('_');
    }
    let mut root =
      Composition { name: &root_name, intent: "combine independent game occurrences", ..Default::default() };
    let mut participants = BTreeSet::new();
    for (item, label) in self.occurrences.iter().zip(&labels) {
      let d = registry[&item.package];
      let mut part = Part { name: label, target: d.name, ..Default::default() };
      for (key, v) in &item.values {
        part.arguments.push((key, Binding::Literal(v.value())));
      }
      for (role, actor) in &item.roles {
        participants.insert(actor.as_str());
        part.roles.push((role, actor));
      }
      root.parts.push(part);
    }
    root.roles = participants.iter().copied().collect();
    defs.push(root);
    let instance = Instance {
      name: "game",
      target: &root_name,
      roles: participants.into_iter().map(|n| (n, n)).collect(),
      ..Default::default()
    };
    let plan = validate(&defs, &[], &instance, env).map_err(|e| e.reason)?;
    let resolved: Vec<BTreeMap<String, Scalar>> = plan
      .root
      .children
      .iter()
      .map(|child| child.values.iter().map(|(&k, &v)| (k.into(), v.into())).collect())
      .collect();
    self.cost = plan.cost;
    self.order = plan.order;
    for (item, values) in self.occurrences.iter_mut().zip(resolved) {
      item.values = values;
    }
    Ok(())
  }
}

#[test]
fn modules_are_explicit_and_names_are_not_ids() {
  let game = "[game]\nformat=1\nid=\"00000000000000000000000000000001\"\ntick=50\ninclude.scene=\"forest\"";
  let child =
    "[instance gem]\nid=\"00000000000000000000000000000002\"\npackage=\"00000000000000000000000000000003\"";
  let mut docs = BTreeMap::from([("root", Document::parse("root", game).unwrap())]);
  assert_eq!(Project::read("root", &docs).unwrap_err(), "missing module");
  docs.insert("forest", Document::parse("forest", child).unwrap());
  let a = Project::read("root", &docs).unwrap();
  docs.insert("forest", Document::parse("forest", &child.replace("gem", "crystal")).unwrap());
  docs.insert("unused", Document::parse("unused", game).unwrap());
  assert_eq!(a.uses, Project::read("root", &docs).unwrap().uses);
}
