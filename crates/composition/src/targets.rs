// SPDX-License-Identifier: MIT OR Apache-2.0
//! Target feasibility and conservative rebuild classification. No code generation.
use crate::{
  Environment,
  catalog::{Entry, Target},
  game::{Contract, Game},
  identity::Id,
  locking::Package,
};
use std::collections::{BTreeMap, BTreeSet};

/// Host-approved immutable binding for this build. Never deserialize approval from the game.
pub struct Approval<'a> {
  /// Exact reviewed source, implementation and direct dependencies.
  pub package: Package,
  /// Authorized catalog record from that revision.
  pub entry: &'a Entry<'a>,
  /// Validated parameter slots this implementation can load without recompilation.
  pub content: Vec<&'a str>,
}

/// Host facts for a particular target.
pub struct Host<'a> {
  /// Platform to prepare.
  pub target: Target,
  /// Reviewed bindings for that platform.
  pub approvals: Vec<Approval<'a>>,
  /// Explicit service grants.
  pub permissions: Vec<&'a str>,
  /// Limit on declared selected code bytes, exclusive of platform overhead.
  pub code_limit: u64,
  /// Available state, bounded work, storage and declared implementation support.
  pub environment: Environment<'a>,
}

/// Checked inputs for later specialization, not a linked program.
#[derive(Debug, Eq, PartialEq)]
pub struct BuildPlan {
  /// Platform selection does not alter the gameplay manifest.
  pub target: Target,
  /// Estimated code bytes counted once per package.
  pub code_bytes: u64,
  /// Selected packages in dense index order.
  pub packages: Vec<Id>,
}

/// Classification of a validated replacement. Save compatibility remains separate.
#[derive(Debug, Eq, PartialEq)]
pub enum Change {
  /// No simulation change. Presentation is outside the gameplay manifest.
  Unchanged,
  /// Re-pin gameplay data for replay; the selected code can remain.
  Content,
  /// Rebuild the specialized simulation.
  Recompile,
}

impl Host<'_> {
  /// Recheck the entire closure; neither lock text nor a package name conveys authority.
  pub fn plan(&self, game: &Game) -> Result<BuildPlan, &'static str> {
    game.check()?;
    let mut approved = BTreeMap::new();
    for a in &self.approvals {
      if approved.insert(a.package.id, a).is_some() {
        return Err("duplicate approval");
      }
    }
    let mut code_bytes = 0u64;
    let mut contracts = vec![];
    let mut packages = vec![];
    let mut effects = BTreeSet::new();
    let mut excludes = BTreeSet::new();
    for pin in game.lock.packages() {
      let a = approved.get(&pin.id).ok_or("review required")?;
      let mut expected = a.package.clone();
      expected.dependencies.sort_unstable();
      if &expected != pin {
        return Err("stale approval");
      }
      let claims = &a.entry.claims;
      let definition = a.entry.definition;
      if !claims.targets.contains(&self.target) {
        return Err("unsupported target");
      }
      if !claims.deterministic {
        return Err("determinism unconfirmed");
      }
      if claims.origin.trim().is_empty()
        || !definition.assurance.evidence.iter().any(|e| !e.trim().is_empty())
      {
        return Err("missing evidence");
      }
      if claims.permissions.iter().any(|s| !self.permissions.contains(s)) {
        return Err("permission required");
      }
      if a.content.iter().any(|slot| !definition.parameters.iter().any(|p| p.name == *slot)) {
        return Err("unknown content slot");
      }
      effects.extend(claims.effects.iter().copied());
      excludes.extend(claims.excludes.iter().copied());
      code_bytes =
        code_bytes.checked_add(claims.code_bytes.ok_or("unknown code cost")?).ok_or("code overflow")?;
      if code_bytes > self.code_limit {
        return Err("code limit");
      }
      packages.push(pin.id);
      contracts.push(Contract { package: pin.clone(), definition });
    }
    if !effects.is_disjoint(&excludes) {
      return Err("conflicting effect");
    }
    game.verify(&contracts, &self.environment)?;
    Ok(BuildPlan { target: self.target, code_bytes, packages })
  }

  /// Only values in explicitly permitted slots can change without recompilation.
  /// Check the old and new requirements against the same authorized host.
  pub fn classify(&self, old: &Game, new: &Game) -> Result<Change, &'static str> {
    self.plan(old)?;
    self.plan(new)?;
    if old == new {
      return Ok(Change::Unchanged);
    }
    let mut adjusted = old.clone();
    for (before, after) in adjusted.occurrences.iter_mut().zip(&new.occurrences) {
      let a = self.approvals.iter().find(|a| a.package.id == before.package).ok_or("review required")?;
      for &slot in &a.content {
        if let (Some(v), Some(next)) = (before.values.get_mut(slot), after.values.get(slot)) {
          v.clone_from(next);
        }
      }
    }
    Ok(if &adjusted == new { Change::Content } else { Change::Recompile })
  }
}

#[test]
fn package_identity_alone_does_not_grant_build_access() {
  use crate::{Cost, game::Occurrence, identity::Revision, locking::Lock};
  let id = |n| Id::from_bytes([n; 16]).unwrap();
  let package =
    Package { id: id(1), revision: Revision(id(2)), implementation: Revision(id(3)), dependencies: vec![] };
  let game = Game {
    id: id(4),
    tick: 60,
    cost: Cost::default(),
    order: vec![],
    lock: Lock::resolve(&[id(1)], &[package]).unwrap(),
    occurrences: vec![Occurrence {
      id: id(5),
      variant: None,
      package: id(1),
      values: BTreeMap::new(),
      roles: BTreeMap::new(),
    }],
  };
  let host = Host {
    target: Target::Native,
    approvals: vec![],
    permissions: vec![],
    code_limit: 0,
    environment: Environment::default(),
  };
  assert_eq!(host.plan(&game), Err("review required"));
}
