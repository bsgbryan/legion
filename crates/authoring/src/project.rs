// SPDX-License-Identifier: MIT OR Apache-2.0
//! Inspect only host-selected inputs. A request never supplies the trust provider.
use crate::{Diagnostic, Files, Result};
use legion_composition::{
  Environment,
  catalog::{Catalog, Context, Entry, Target},
  game::{Contract, Game, Project},
  identity::Id,
  locking::{Lock, Package, Update},
  source::Document,
  targets::{Approval, BuildPlan, Host},
};
use std::collections::{BTreeMap, BTreeSet};

/// Reviewed provider binding, including data-only slots.
pub struct Binding<'a> {
  /// Immutable package provenance.
  pub pin: Package,
  /// Authorized contract in one visible scope.
  pub entry: Entry<'a>,
  /// Explicit content-only parameters.
  pub content: Vec<&'a str>,
}
/// Host-owned view of one project; construct a new one for changed approvals.
pub struct Profile<'a> {
  /// Only the authorized definitions; private, unavailable records must not be supplied.
  pub bindings: Vec<Binding<'a>>,
  /// Available state and system support.
  pub environment: Environment<'a>,
  /// Current service grants.
  pub permissions: Vec<&'a str>,
  /// Maximum declared code footprint per target.
  pub code_limit: u64,
}
/// Validated simulation and both platform feasibility checks.
#[derive(Debug, Eq, PartialEq)]
pub struct Inspection {
  /// Canonical requirements, never an executable.
  pub game: Game,
  /// Native then Wasm.
  pub plans: [BuildPlan; 2],
}
/// Parse only explicitly supplied game modules. No implicit filesystem access.
pub fn sources(files: &Files) -> Result<Project> {
  let mut modules = BTreeMap::new();
  for (name, text) in files.iter().filter(|(k, _)| k.ends_with(".legion")) {
    modules.insert(name.as_str(), Document::parse(name, text)?);
  }
  Ok(Project::read("Game.legion", &modules)?)
}
/// Parse without updating or repairing noncanonical text.
pub fn lock(files: &Files) -> Result<Lock> {
  Ok(Lock::parse(files.get("Game.lock").ok_or("missing lock")?)?)
}
impl Profile<'_> {
  /// Inspect the authorized catalog inside a scoped borrow.
  pub fn catalog<T>(&self, f: impl FnOnce(&Catalog<'_>) -> Result<T>) -> Result<T> {
    let entries: Vec<_> = self.bindings.iter().map(|b| b.entry.clone()).collect();
    let scopes: Vec<_> = entries.iter().map(|e| e.scope).collect::<BTreeSet<_>>().into_iter().collect();
    f(&Catalog::build(&entries, &scopes)?)
  }
  /// Independent target facts for discovery, prior to whole-game assessment.
  pub fn context(&self, target: Target) -> Context<'_> {
    Context {
      target,
      reviewed: self.bindings.iter().map(|b| b.entry.key()).collect(),
      permissions: self.permissions.clone(),
      linked: vec![],
      code_budget: self.code_limit,
      environment: self.environment.clone(),
    }
  }
  /// Explicit proposal. No file writes, including on stale locks.
  pub fn update(&self, files: &Files) -> Result<Update> {
    let roots = sources(files)?.roots();
    let pins: Vec<_> = self.bindings.iter().map(|b| b.pin.clone()).collect();
    Ok(lock(files)?.propose_update(&roots, &pins)?)
  }
  /// Produce a host view without permitting clients to alter approvals.
  pub fn host(&self, target: Target) -> Host<'_> {
    Host {
      target,
      approvals: self
        .bindings
        .iter()
        .map(|b| Approval { package: b.pin.clone(), entry: &b.entry, content: b.content.clone() })
        .collect(),
      permissions: self.permissions.clone(),
      code_limit: self.code_limit,
      environment: self.environment.clone(),
    }
  }
  /// Validate the actual combined game, not just independently viable candidates.
  pub fn inspect(&self, files: &Files) -> Result<Inspection> {
    if let Some(text) = files.get("Decisions.lap") {
      crate::decisions::check(text, files)
        .map_err(|reason| Diagnostic::new("decision.conflict", reason, "Decisions.lap"))?;
    }
    let project = sources(files)?;
    let contracts: Vec<_> = self
      .bindings
      .iter()
      .map(|b| Contract { package: b.pin.clone(), definition: b.entry.definition })
      .collect();
    let game = project.build(&lock(files)?, &contracts, &self.environment)?;
    let plans = [self.host(Target::Native).plan(&game)?, self.host(Target::Wasm).plan(&game)?];
    Ok(Inspection { game, plans })
  }
}
impl Inspection {
  /// Include transitive package consumers and direct variant references.
  pub fn consumers(&self, id: Id) -> Result<Vec<Id>> {
    let mut affected = BTreeSet::from([id]);
    let mut reverse = BTreeMap::<Id, Vec<Id>>::new();
    for p in self.game.lock.packages() {
      for dep in &p.dependencies {
        reverse.entry(*dep).or_default().push(p.id);
      }
    }
    let mut pending = vec![id];
    while let Some(next) = pending.pop() {
      for &parent in reverse.get(&next).into_iter().flatten() {
        if affected.insert(parent) {
          pending.push(parent);
        }
      }
    }
    if !self.game.lock.packages().any(|p| p.id == id)
      && !self.game.occurrences.iter().any(|o| o.variant == Some(id))
    {
      return Err(Diagnostic::new("identity.unknown", "not selected", id.to_string()));
    }
    Ok(
      self
        .game
        .occurrences
        .iter()
        .filter(|o| affected.contains(&o.package) || o.variant == Some(id))
        .map(|o| o.id)
        .collect(),
    )
  }
}

/// Trusted example provider shared with the offline village build. No plugin loading.
#[path = "../../composition/examples/village/mod.rs"]
mod village;
/// Run with the built-in example provider. Extra independent gate slots permit local additions.
pub fn with_village<T>(f: impl FnOnce(&Profile<'_>) -> T) -> T {
  use legion_composition::{Cost, State, catalog::Claims, identity::Revision};
  let mut defs = [village::crystal(), village::door(), village::potion(), village::blacksmith()];
  for d in &mut defs {
    d.assurance.evidence.push("village contract checks");
  }
  let id = |n: u128| Id::from_bytes(n.to_be_bytes()).expect("nonzero fixture ID");
  let bindings = defs
    .iter()
    .zip(["max-health", "unlock", "refresh", "repair"])
    .enumerate()
    .map(|(i, (d, effect))| {
      let n = i as u128 + 1;
      let mut entry = Entry::new("village", d);
      entry.claims = Claims {
        effects: vec![effect],
        capabilities: vec![effect],
        origin: "Legion village fixture",
        targets: vec![Target::Native, Target::Wasm],
        deterministic: true,
        code_bytes: Some(64),
        ..Default::default()
      };
      if i == 0 {
        entry.aliases.push("Heart Container");
        entry.claims.effects.push("saved");
      }
      Binding {
        pin: Package {
          id: id(n),
          revision: Revision(id(n + 256)),
          implementation: Revision(id(n + 512)),
          dependencies: vec![],
        },
        entry,
        content: if i == 0 { vec!["amount"] } else { vec![] },
      }
    })
    .collect();
  let mut environment = village::environment();
  environment.available.extend([
    State::Component("player2", "keys"),
    State::Component("gate2", "locked"),
    State::Component("player3", "keys"),
    State::Component("gate3", "locked"),
  ]);
  environment.budget = Cost { bytes: 128, work: 32 };
  f(&Profile { bindings, environment, permissions: vec![], code_limit: 256 })
}
#[cfg(test)]
pub(crate) fn fixture() -> Files {
  Files::from([
    ("Game.legion".into(), include_str!("../../composition/examples/village/Game.legion").into()),
    ("scene.legion".into(), include_str!("../../composition/examples/village/scene.legion").into()),
    ("Game.lock".into(), include_str!("../../composition/examples/village/Game.lock").into()),
  ])
}
#[test]
fn exact_consumers_and_pins() {
  with_village(|p| {
    let mut input = fixture();
    let view = p.inspect(&input).unwrap();
    assert_eq!(view.consumers(p.bindings[1].pin.id).unwrap().len(), 2);
    assert_eq!(view.plans[0].code_bytes, 256);
    input.insert("Game.lock".into(), String::new());
    assert_eq!(p.inspect(&input).unwrap_err().code, "dependency.invalid");
    assert_eq!(p.update(&input).unwrap().changed.len(), 4);
  });
}
