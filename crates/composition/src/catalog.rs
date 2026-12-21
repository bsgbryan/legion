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
  pub fn key(&self) -> Key<'a> {
    (self.scope, self.definition.name)
  }
}

/// Immutable view. The trusted host, never the search query, supplies scope grants.
#[derive(Debug)]
pub struct Catalog<'a> {
  terms: BTreeMap<String, Vec<Key<'a>>>,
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
      if entry.definition.intent.trim().is_empty() {
        return Err(error(entry.scope, "missing intent", name));
      }
      entry.check_claims()?;
      if visible.insert(entry.key(), entry).is_some() {
        return Err(error(entry.scope, "duplicate entry", name));
      }
    }
    let mut terms = BTreeMap::<String, Vec<Key>>::new();
    for (&key, entry) in &visible {
      for word in entry.terms() {
        let posting = terms.entry(word.to_lowercase()).or_default();
        if posting.last() != Some(&key) {
          posting.push(key);
        }
      }
    }
    Ok(Self { entries: visible, terms })
  }

  /// Index payload including string and posting capacities, excluding borrowed
  /// definitions, map node slack, allocator overhead and transient construction.
  pub fn index_payload_bytes(&self) -> usize {
    let entries = self.entries.len() * size_of::<(Key, &Entry)>();
    let terms = self
      .terms
      .iter()
      .map(|(term, posting)| {
        size_of::<(String, Vec<Key>)>() + term.capacity() + posting.capacity() * size_of::<Key>()
      })
      .sum::<usize>();
    size_of::<Self>() + entries + terms
  }

  /// Hidden and missing definitions are indistinguishable.
  pub fn inspect(&self, key: Key<'_>) -> Option<&'a Entry<'a>> {
    self.entries.get(&key).copied()
  }

  /// Never resolve a collision by registration order.
  pub fn named(&self, name: &str) -> Result<&'a Entry<'a>, Diagnostic> {
    let mut matches = self.entries.values().filter(|e| e.definition.name == name);
    let found = matches.next().ok_or_else(|| error("catalog", "unknown entry", name))?;
    if matches.next().is_some() {
      return Err(error("catalog", "ambiguous entry", name));
    }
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
    assert_eq!(
      Catalog::build(&entries, &[]).unwrap().named("run").unwrap_err(),
      error("catalog", "unknown entry", "run")
    );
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
      if !d.parts.iter().any(|p| p.target == name) {
        return Err(error(d.name, "unused import", name));
      }
    }
    for effect in &c.effects {
      if c.excludes.contains(effect) {
        return Err(error(d.name, "contradictory effect", effect));
      }
    }
    unique(d.name, d.parameters.iter().map(|p| p.name))?;
    for p in &d.parameters {
      if !p.domain.valid() {
        return Err(error(d.name, "invalid domain", p.name));
      }
      if p.default.is_some_and(|v| !p.domain.accepts(v)) {
        return Err(error(d.name, "invalid default", p.name));
      }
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
  def.parameters.push(Parameter {
    name: "amount",
    domain: Domain::Range(1, 5),
    default: Some(Value::Number(6)),
  });
  assert_eq!(
    Catalog::build(&[Entry::new("game", &def)], &["game"]).unwrap_err(),
    error("heal", "invalid default", "amount")
  );
}

impl<'a> Entry<'a> {
  fn terms(&self) -> impl Iterator<Item = &'a str> + '_ {
    std::iter::once(self.definition.name)
      .chain(self.aliases.iter().copied())
      .chain(self.claims.capabilities.iter().copied())
      .chain(self.claims.effects.iter().copied())
  }
}

/// All filters are conjunctive. Queries narrow, never expand, scope grants.
#[derive(Default)]
pub struct Query<'a> {
  /// Case-insensitive full name, alias, capability or effect.
  pub term: Option<&'a str>,
  /// Exact permitted scope.
  pub scope: Option<&'a str>,
  /// Optional category restriction.
  pub kind: Option<Kind>,
  /// Required capabilities, case-sensitive.
  pub capabilities: Vec<&'a str>,
  /// Required observable guarantees.
  pub effects: Vec<&'a str>,
  /// Required parameter domains must accept these values.
  pub values: Vec<(&'a str, Value<'a>)>,
}

/// Why a search term matched. Matching never proves executable compatibility.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Match {
  /// Exact definition name.
  Name,
  /// Explicit synonym.
  Alias,
  /// Declared capability.
  Capability,
  /// Observable guarantee.
  Effect,
  /// Structured filters only.
  Filters,
}

impl<'a> Catalog<'a> {
  /// Search the smallest applicable posting, then verify every requested filter.
  /// Compositions precede primitives; ties within a category use scope and name.
  pub fn search(&self, q: &Query<'_>) -> Result<Vec<(&'a Entry<'a>, Match)>, Diagnostic> {
    unique("query", q.values.iter().map(|v| v.0))?;
    let mut keys: Option<&Vec<Key>> = None;
    for word in q.term.into_iter().chain(q.capabilities.iter().chain(&q.effects).copied()) {
      let Some(list) = self.terms.get(&word.to_lowercase()) else {
        return Ok(vec![]);
      };
      if keys.is_none_or(|k| list.len() < k.len()) {
        keys = Some(list);
      }
    }
    let term = q.term.map(str::to_lowercase);
    let mut results = vec![];
    let mut consider = |entry: &'a Entry<'a>| {
      let c = &entry.claims;
      if q.scope.is_some_and(|s| s != entry.scope)
        || q.kind.is_some_and(|k| k != entry.kind)
        || !q.capabilities.iter().all(|x| c.capabilities.contains(x))
        || !q.effects.iter().all(|x| c.effects.contains(x))
        || !q.values.iter().all(|&(name, value)| {
          entry.definition.parameters.iter().any(|p| p.name == name && p.domain.accepts(value))
        })
      {
        return;
      }
      let reason = if let Some(t) = &term {
        let matches = |name: &&str| name.to_lowercase() == *t;
        if matches(&entry.definition.name) {
          Match::Name
        } else if entry.aliases.iter().any(matches) {
          Match::Alias
        } else if c.capabilities.iter().any(matches) {
          Match::Capability
        } else if c.effects.iter().any(matches) {
          Match::Effect
        } else {
          return;
        }
      } else {
        Match::Filters
      };
      results.push((entry, reason));
    };
    if let Some(list) = keys {
      for key in list {
        consider(self.entries[key]);
      }
    } else {
      for entry in self.entries.values() {
        consider(entry);
      }
    }
    results.sort_by_key(|(entry, _)| (entry.kind, entry.key()));
    Ok(results)
  }
}

#[test]
fn search_intersects_terms_and_prefers_compositions() {
  let d = Composition {
    name: "Haste",
    intent: "speed up",
    parameters: vec![Parameter { name: "factor", domain: Domain::Range(2, 4), default: None }],
    ..Default::default()
  };
  let mut entry = Entry::new("game", &d);
  entry.aliases.push("Sprint");
  entry.claims.capabilities.push("modify");
  entry.claims.effects.push("faster");
  let mut primitive = entry.clone();
  primitive.scope = "base";
  primitive.kind = Kind::System;
  let entries = [primitive, entry];
  let view = Catalog::build(&entries, &["game", "base"]).unwrap();
  for (term, reason) in [
    ("haste", Match::Name),
    ("SPRINT", Match::Alias),
    ("modify", Match::Capability),
    ("faster", Match::Effect),
  ] {
    let mut q = Query {
      term: Some(term),
      effects: vec!["faster"],
      capabilities: vec!["modify"],
      values: vec![("factor", Value::Number(2))],
      ..Default::default()
    };
    let hits = view.search(&q).unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!((hits[0].0.scope, hits[0].1), ("game", reason));
    q.scope = Some("base");
    assert_eq!(view.search(&q).unwrap().len(), 1);
    q.values[0].1 = Value::Number(5);
    assert!(view.search(&q).unwrap().is_empty());
  }
}

/// Requested guarantees and explicit bindings. No implicit values or role inference.
#[derive(Default, Clone, Debug)]
pub struct Need<'a> {
  /// Required observable effects across the selected roots.
  pub effects: Vec<&'a str>,
  /// Effects prohibited anywhere in the selected tree.
  pub forbidden: Vec<&'a str>,
  /// Apply each binding to all selected roots declaring that parameter.
  pub values: Vec<(&'a str, Value<'a>)>,
  /// Local role to concrete participant, shared by matching root roles.
  pub roles: Vec<(&'a str, &'a str)>,
  /// Require a single root with one explicit group (not a transaction over parts).
  pub group: Option<Support<'a>>,
}

/// Trusted caller facts for one immutable view; never supplied by a search term.
pub struct Context<'a> {
  /// Compiled target.
  pub target: Target,
  /// Entries independently cleared for this build, including rights and evidence.
  pub reviewed: Vec<Key<'a>>,
  /// Previously authorized services.
  pub permissions: Vec<&'a str>,
  /// Implementations already linked, not free runtime instances.
  pub linked: Vec<Key<'a>>,
  /// Remaining executable byte budget.
  pub code_budget: u64,
  /// Available state, group support and remaining occurrence budgets.
  pub environment: Environment<'a>,
}

/// Checked incremental requirements, not a proof of native code behavior.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Assessment<'a> {
  /// Missing effects. A nonempty list means partial, never a solution.
  pub missing: Vec<&'a str>,
  /// At least one supplied value differs from a default or fills a required slot.
  pub configured: bool,
  /// Per-occurrence storage and work, including descendants.
  pub cost: Cost,
  /// Incremental code estimate, counted once per new definition.
  pub code_bytes: u64,
  /// Fully qualified dependencies including the roots.
  pub selected: Vec<Key<'a>>,
  /// Phase 24 execution order for review.
  pub order: Vec<String>,
}

#[derive(Default)]
struct Selection<'a> {
  entries: BTreeMap<&'a str, &'a Entry<'a>>,
  stack: Vec<Key<'a>>,
  code: u64,
  occurrences: usize,
}

impl<'a> Catalog<'a> {
  fn visit(&self, key: Key<'a>, ctx: &Context<'_>, set: &mut Selection<'a>) -> Result<(), Diagnostic> {
    let (scope, name) = key;
    let e = self.inspect(key).ok_or_else(|| error(scope, "missing dependency", name))?;
    if set.stack.contains(&key) {
      return Err(error(scope, "composition cycle", name));
    }
    if set.stack.len() >= DEPTH {
      return Err(error(scope, "depth limit", name));
    }
    set.occurrences += 1;
    if set.occurrences > OCCURRENCES {
      return Err(error(scope, "occurrence limit", name));
    }
    let c = &e.claims;
    if let Some(old) = set.entries.insert(name, e) {
      if old.scope != scope {
        return Err(error(scope, "ambiguous dependency", name));
      }
    } else {
      if !c.targets.contains(&ctx.target) {
        return Err(error(scope, "unsupported target", name));
      }
      if !c.deterministic {
        return Err(error(scope, "determinism unconfirmed", name));
      }
      if c.origin.trim().is_empty() || !e.definition.assurance.evidence.iter().any(|s| !s.trim().is_empty()) {
        return Err(error(scope, "missing evidence", name));
      }
      if !ctx.reviewed.contains(&key) {
        return Err(error(scope, "review required", name));
      }
      for service in &c.permissions {
        if !ctx.permissions.contains(service) {
          return Err(error(name, "permission required", service));
        }
      }
      if !ctx.linked.contains(&key) {
        let bytes = c.code_bytes.ok_or_else(|| error(scope, "unknown code cost", name))?;
        set.code = set.code.checked_add(bytes).ok_or_else(|| error(name, "cost overflow", "code"))?;
        if set.code > ctx.code_budget {
          return Err(error(name, "budget exceeded", "code"));
        }
      }
    }
    set.stack.push(key);
    for part in &e.definition.parts {
      let child = c.imports.iter().find(|k| k.1 == part.target).copied().unwrap_or((scope, part.target));
      self.visit(child, ctx, set)?;
    }
    set.stack.pop();
    Ok(())
  }

  /// Check selected roots together. Never infer atomicity or sequencing across roots.
  /// An error blocks reuse; success with missing effects is only a partial match.
  pub fn assess(
    &self,
    roots: &[Key<'a>],
    need: &Need<'a>,
    ctx: &Context<'_>,
  ) -> Result<Assessment<'a>, Diagnostic> {
    if roots.is_empty() || roots.len() > OCCURRENCES {
      return Err(error("request", "invalid root count", "roots"));
    }
    need.check()?;
    unique("roots", roots.iter().map(|k| k.1))?;
    let mut set = Selection::default();
    for &key in roots {
      self.visit(key, ctx, &mut set)?;
    }
    for e in set.entries.values() {
      for effect in &e.claims.effects {
        if need.forbidden.contains(effect)
          || set.entries.values().any(|other| other.claims.excludes.contains(effect))
        {
          return Err(error(e.definition.name, "conflicting effect", effect));
        }
      }
      for effect in &need.effects {
        if e.claims.excludes.contains(effect) {
          return Err(error(e.definition.name, "excluded requirement", effect));
        }
      }
    }
    if let Some(group) = &need.group {
      let d = self.entries[&roots[0]].definition;
      if roots.len() != 1
        || !d.parts.is_empty()
        || d.rules.len() != 1
        || d.rules[0].failure != group.failure
        || !d.rules[0].behavior.actions().iter().map(|a| a.name).eq(group.actions.iter().copied())
      {
        return Err(error("request", "group mismatch", d.name));
      }
    }
    let mut defs: Vec<_> = set.entries.values().map(|e| e.definition.clone()).collect();
    let mut combined =
      Composition { name: "proposal", intent: "check independent roots", ..Default::default() };
    let mut configured = false;
    let mut used = std::collections::BTreeSet::new();
    let mut covered = std::collections::BTreeSet::new();
    for key in roots {
      let e = self.entries[key];
      // A set union would hide double application. Only an explicit authored
      // contract can say whether repeated effects are idempotent or intentional.
      for &effect in &e.claims.effects {
        if !covered.insert(effect) {
          return Err(error(e.definition.name, "overlapping effect", effect));
        }
      }
      let d = e.definition;
      let mut part = Part { name: d.name, target: d.name, ..Default::default() };
      for &role in &d.roles {
        if !combined.roles.contains(&role) {
          combined.roles.push(role);
        }
        part.roles.push((role, role));
      }
      for &(name, value) in &need.values {
        if let Some(p) = d.parameters.iter().find(|p| p.name == name) {
          configured |= p.default != Some(value);
          used.insert(name);
          part.arguments.push((name, Binding::Literal(value)));
        }
      }
      combined.parts.push(part);
    }
    for &(name, _) in &need.values {
      if !used.contains(name) {
        return Err(error("request", "unknown parameter", name));
      }
    }
    let mut instance = Instance { name: "review", roles: need.roles.clone(), ..Default::default() };
    let mut label = String::from("proposal");
    if roots.len() == 1 {
      instance.target = roots[0].1;
      instance.values.clone_from(&need.values);
    } else {
      while set.entries.contains_key(label.as_str()) {
        label.push('_');
      }
      combined.name = &label;
      instance.target = &label;
      defs.push(combined);
    }
    let plan = validate(&defs, &[], &instance, &ctx.environment)?;
    Ok(Assessment {
      configured,
      code_bytes: set.code,
      cost: plan.cost,
      order: plan.order,
      selected: set.entries.values().map(|e| e.key()).collect(),
      missing: need.effects.iter().copied().filter(|s| !covered.contains(s)).collect(),
    })
  }
}

#[cfg(test)]
mod compatibility {
  use super::*;
  #[test]
  fn dependencies_require_their_own_review_and_support() {
    let mut leaf = Composition { name: "effect", intent: "change", ..Default::default() };
    leaf.assurance.evidence.push("fixture");
    let mut parent = leaf.clone();
    parent.name = "pickup";
    parent.parts.push(Part { name: "apply", target: "effect", ..Default::default() });
    let mut entries = [Entry::new("game", &parent), Entry::new("base", &leaf)];
    for e in &mut entries {
      e.claims = Claims {
        origin: "local",
        deterministic: true,
        targets: vec![Target::Native],
        code_bytes: Some(4),
        ..Default::default()
      };
    }
    let dependency = entries[1].key();
    entries[0].claims.imports.push(dependency);
    entries[0].claims.effects.push("health");
    let mut ctx = Context {
      target: Target::Native,
      reviewed: vec![entries[0].key()],
      linked: vec![],
      permissions: vec![],
      code_budget: 8,
      environment: Environment::default(),
    };
    let need = Need { effects: vec!["health", "save"], ..Default::default() };
    let root = [entries[0].key()];
    let local = Catalog::build(&entries, &["game"]).unwrap();
    assert_eq!(local.assess(&root, &need, &ctx).unwrap_err().reason, "missing dependency");
    let view = Catalog::build(&entries, &["game", "base"]).unwrap();
    assert_eq!(view.assess(&root, &need, &ctx).unwrap_err().reason, "review required");
    ctx.reviewed.push(entries[1].key());
    let partial = view.assess(&root, &need, &ctx).unwrap();
    assert_eq!(partial.missing, ["save"]);
    assert_eq!(partial.code_bytes, 8);
    ctx.target = Target::Wasm;
    assert_eq!(view.assess(&root, &need, &ctx).unwrap_err().reason, "unsupported target");
  }
}

/// Soft preferences applied only after mandatory constraints.
#[derive(Clone, Copy, Debug, Default)]
pub enum Priority {
  /// Work, persistent bytes, then new executable bytes.
  #[default]
  Runtime,
  /// New executable bytes, persistent bytes, then work.
  Footprint,
}

/// Finite search envelope. Defaults permit references/configuration only.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
  /// Maximum indexed posting visits, including duplicates and primitives.
  pub visits: usize,
  /// Maximum sets submitted to compatibility checks.
  pub attempts: usize,
  /// Maximum independent roots to combine. One forbids synthesis.
  pub width: usize,
  /// Ranking policy for admissible alternatives.
  pub priority: Priority,
}
impl Default for Limits {
  fn default() -> Self {
    Self { visits: 256, attempts: 256, width: 1, priority: Priority::Runtime }
  }
}

/// Immutable, inspectable alternative. Never applies edits or grants permissions.
#[derive(Debug)]
pub struct Proposal<'a> {
  /// One reference/configuration or several independent parts.
  pub roots: Vec<Key<'a>>,
  /// Costs, dependencies, rule order and coverage gaps.
  pub assessment: Assessment<'a>,
}

/// Results for one request. Exhaustive only within the specified search model.
#[derive(Debug)]
pub struct Report<'a> {
  /// Original values, roles and constraints for reproducing every alternative.
  pub request: Need<'a>,
  /// Complete solutions, preferred first.
  pub solutions: Vec<Proposal<'a>>,
  /// Valid fragments with explicit missing behavior, never recommended as complete.
  pub partial: Vec<Proposal<'a>>,
  /// First blocking diagnostic per rejected set.
  pub rejected: Vec<(Vec<Key<'a>>, Diagnostic)>,
  /// True if a visit, width or attempt bound prevented exploration.
  pub incomplete: bool,
  /// Posting visits actually consumed.
  pub visits: usize,
  /// Assessments actually attempted.
  pub attempts: usize,
}

impl Need<'_> {
  fn check(&self) -> Result<(), Diagnostic> {
    if self.effects.is_empty() {
      return Err(error("request", "missing effects", "effects"));
    }
    unique("request", self.effects.iter().copied())?;
    unique("request", self.forbidden.iter().copied())?;
    unique("request", self.values.iter().map(|v| v.0))?;
    unique("request", self.roles.iter().map(|r| r.0))?;
    for effect in &self.effects {
      if self.forbidden.contains(effect) {
        return Err(error("request", "contradictory effect", effect));
      }
    }
    Ok(())
  }
}

impl<'a> Catalog<'a> {
  /// Try subsets of relevant Composition roots, smallest first. No implicit
  /// sequencing, generated Rust, automatic promotion or partial application.
  pub fn propose(
    &self,
    need: &Need<'a>,
    ctx: &Context<'_>,
    limits: Limits,
  ) -> Result<Report<'a>, Diagnostic> {
    need.check()?;
    if !(1..=OCCURRENCES).contains(&limits.width) {
      return Err(error("request", "invalid width", "roots"));
    }
    let mut report = Report {
      request: need.clone(),
      solutions: vec![],
      partial: vec![],
      rejected: vec![],
      incomplete: false,
      visits: 0,
      attempts: 0,
    };
    let mut pool = std::collections::BTreeSet::new();
    'scan: for effect in &need.effects {
      if let Some(keys) = self.terms.get(&effect.to_lowercase()) {
        for &key in keys {
          if report.visits == limits.visits {
            report.incomplete = true;
            break 'scan;
          }
          report.visits += 1;
          let e = self.entries[&key];
          if e.kind == Kind::Composition && e.claims.effects.contains(effect) {
            pool.insert(key);
          }
        }
      }
    }
    let pool: Vec<_> = pool.into_iter().collect();
    let width = if need.group.is_some() { 1 } else { limits.width };
    // One root per distinct requested effect is the supported synthesis model.
    let possible = pool.len().min(need.effects.len());
    report.incomplete |= need.group.is_none() && possible > width;
    'sizes: for size in 1..=width.min(possible) {
      let mut indices: Vec<_> = (0..size).collect();
      loop {
        if report.attempts == limits.attempts {
          report.incomplete = true;
          break 'sizes;
        }
        report.attempts += 1;
        let roots: Vec<_> = indices.iter().map(|&i| pool[i]).collect();
        match self.assess(&roots, need, ctx) {
          Ok(assessment) => {
            let alternatives =
              if assessment.missing.is_empty() { &mut report.solutions } else { &mut report.partial };
            alternatives.push(Proposal { roots, assessment });
          }
          Err(reason) => report.rejected.push((roots, reason)),
        }
        // Advance a fixed-size subset in place rather than allocating its power set.
        let Some(i) = (0..size).rev().find(|&i| indices[i] < pool.len() - size + i) else {
          break;
        };
        indices[i] += 1;
        for j in i + 1..size {
          indices[j] = indices[j - 1] + 1;
        }
      }
    }
    for list in [&mut report.solutions, &mut report.partial] {
      list.sort_by_key(|p| {
        let a = &p.assessment;
        let costs = match limits.priority {
          Priority::Runtime => (a.cost.work, a.cost.bytes, a.code_bytes),
          Priority::Footprint => (a.code_bytes, a.cost.bytes, a.cost.work),
        };
        (a.missing.len(), costs, p.roots.len(), a.configured, a.selected.len())
      });
    }
    Ok(report)
  }
}

#[test]
fn bounded_planning_reports_exhaustion_and_recovers() {
  let mut a = Composition { name: "a", intent: "increase health", ..Default::default() };
  a.assurance.evidence.push("test");
  let b = Composition { name: "b", intent: "reduce speed", ..a.clone() };
  let mut entries = [Entry::new("game", &b), Entry::new("game", &a)];
  for e in &mut entries {
    e.claims = Claims {
      effects: vec![e.definition.name],
      targets: vec![Target::Native],
      origin: "local",
      code_bytes: Some(1),
      deterministic: true,
      ..Default::default()
    };
  }
  let view = Catalog::build(&entries, &["game"]).unwrap();
  let ctx = Context {
    target: Target::Native,
    reviewed: entries.iter().map(Entry::key).collect(),
    linked: vec![],
    permissions: vec![],
    code_budget: 2,
    environment: Environment::default(),
  };
  let need = Need { effects: vec!["a", "b"], ..Default::default() };
  let mut limits = Limits { width: 2, attempts: 2, ..Default::default() };
  let short = view.propose(&need, &ctx, limits).unwrap();
  assert!(short.incomplete && short.solutions.is_empty());
  assert_eq!(short.partial[0].assessment.missing, ["b"]);
  limits.attempts = 3;
  let full = view.propose(&need, &ctx, limits).unwrap();
  assert!(!full.incomplete);
  assert_eq!(full.solutions[0].roots, [("game", "a"), ("game", "b")]);
  limits.visits = 0;
  assert!(view.propose(&need, &ctx, limits).unwrap().incomplete);
}
