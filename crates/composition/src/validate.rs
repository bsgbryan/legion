// SPDX-License-Identifier: MIT OR Apache-2.0

use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// Declared support for an exact ordered action group. No implicit rollback.
#[derive(Clone, Debug)]
pub struct Support<'a> {
  /// Native operations in execution order.
  pub actions: Vec<&'a str>,
  /// Failure mode implemented for the group as a whole.
  pub failure: Failure,
}

/// Explicit facts provided by the caller for one validation target.
#[derive(Clone, Debug, Default)]
pub struct Environment<'a> {
  /// Initial state with concrete participant names, not local roles.
  pub available: Vec<State<'a>>,
  /// Events supplied at a tick boundary by the surrounding simulation.
  pub events: Vec<&'a str>,
  /// Supported predicate names.
  pub predicates: Vec<&'a str>,
  /// Permitted action sequences and their declared failure modes.
  pub support: Vec<Support<'a>>,
  /// Inclusive limits; default zero is not unlimited.
  pub budget: Cost,
}

/// Validated description, not a proof of executable behavior.
#[derive(Debug)]
pub struct Plan<'a> {
  /// Final values and role bindings.
  pub root: Resolved<'a>,
  /// Fully qualified rule paths, prerequisites before dependents.
  pub order: Vec<String>,
  /// Sum of declared costs, counting every occurrence.
  pub cost: Cost,
}

/// Check a selected instance. Report the first error without cascading.
/// Access conflicts are conservative even for different triggers. Emitted
/// events are outputs, not implicit same-tick inputs or dependency edges.
pub fn validate<'a>(definitions: &'a [Composition<'a>], variants: &'a [Variant<'a>],
                    instance: &Instance<'a>, env: &Environment<'a>) -> Result<Plan<'a>, Diagnostic> {
  let root = resolve(definitions, variants, instance)?;
  let mut state = BTreeSet::new();
  for &item in &env.available {
    check_name(&root.path, item)?;
    if !state.insert(item) { return Err(issue(&root.path, "duplicate provider", item)); }
  }
  unique(&root.path, env.events.iter().copied())?;
  unique(&root.path, env.predicates.iter().copied())?;
  let mut cost = Cost::default();
  collect(&root, &mut state, &mut cost, env.budget)?;
  let order = check(&root, &state, env)?.order;
  Ok(Plan { root, cost, order })
}

fn issue(path: &str, reason: &'static str, state: State<'_>) -> Diagnostic {
  error(path, reason, &format!("{state:?}"))
}

fn check_name(path: &str, item: State<'_>) -> Result<(), Diagnostic> {
  match item {
    State::Component(role, field) => { unique(path, [role])?; unique(path, [field]) }
    State::Resource(name) => unique(path, [name]),
  }
}

impl<'a> Resolved<'a> {
  fn bind(&self, state: State<'a>) -> Result<State<'a>, Diagnostic> {
    check_name(&self.path, state)?;
    match state {
      State::Resource(_) => Ok(state),
      State::Component(role, field) => self.roles.get(role).map(|who| State::Component(who, field))
        .ok_or_else(|| error(&self.path, "unknown role", role)),
    }
  }
}

fn collect<'a>(node: &Resolved<'a>, state: &mut BTreeSet<State<'a>>, total: &mut Cost, budget: Cost)
  -> Result<(), Diagnostic>
{
  let d = node.definition;
  if d.intent.trim().is_empty() { return Err(error(&node.path, "missing intent", d.name)); }
  for (label, sum, n, max) in [("bytes", &mut total.bytes, d.cost.bytes, budget.bytes),
                               ("work", &mut total.work, d.cost.work, budget.work)] {
    *sum = sum.checked_add(n).ok_or_else(|| error(&node.path, "cost overflow", label))?;
    if *sum > max { return Err(error(&node.path, "budget exceeded", label)); }
  }
  for &provided in &d.provides {
    let item = node.bind(provided)?;
    if !state.insert(item) { return Err(issue(&node.path, "duplicate provider", item)); }
  }
  for child in &node.children { collect(child, state, total, budget)?; }
  Ok(())
}

#[derive(Default)]
struct Group<'a> {
  reads: BTreeSet<State<'a>>,
  writes: BTreeSet<State<'a>>,
  order: Vec<String>,
}

impl Group<'_> {
  fn conflicts(&self, other: &Self) -> bool {
    !self.writes.is_disjoint(&other.writes) || !self.writes.is_disjoint(&other.reads)
      || !self.reads.is_disjoint(&other.writes)
  }
}

fn rule_group<'a>(node: &Resolved<'a>, rule: &Rule<'a>, env: &Environment<'a>) -> Result<Group<'a>, Diagnostic> {
  let path = format!("{}/{}", node.path, rule.name);
  let mut group = Group::default();
  let d = node.definition;
  let access = |s: State<'a>| {
    if !d.requires.contains(&s) && !d.provides.contains(&s) {
      return Err(issue(&path, "undeclared access", s));
    }
    node.bind(s)
  };
  if let Trigger::Event(event) = rule.trigger && !env.events.contains(&event) {
    return Err(error(&path, "unknown event", event));
  }
  if let Behavior::When { conditions, .. } = &rule.behavior {
    for &(predicate, state) in conditions {
      if !env.predicates.contains(&predicate) { return Err(error(&path, "unknown predicate", predicate)); }
      group.reads.insert(access(state)?);
    }
  }
  let actions = rule.behavior.actions();
  if actions.is_empty() { return Err(error(&path, "empty rule", rule.name)); }
  for action in actions {
    unique(&path, [action.name])?;
    for arg in &action.arguments {
      if !node.values.contains_key(arg) { return Err(error(&path, "unknown argument", arg)); }
    }
    for event in &action.emits { unique(&path, [*event])?; }
    if rule.failure == Failure::BestEffort && (!action.writes.is_empty() || !action.emits.is_empty()) {
      return Err(error(&path, "authoritative optional effect", action.name));
    }
    for &s in &action.reads { group.reads.insert(access(s)?); }
    for &s in &action.writes { group.writes.insert(access(s)?); }
  }
  if !env.support.iter().any(|s| s.failure == rule.failure &&
    s.actions.iter().copied().eq(actions.iter().map(|a| a.name))) {
    return Err(error(&path, "unsupported action group", &format!("{:?}", rule.failure)));
  }
  group.order.push(path);
  Ok(group)
}

fn check<'a>(node: &Resolved<'a>, state: &BTreeSet<State<'a>>, env: &Environment<'a>)
  -> Result<Group<'a>, Diagnostic>
{
  let d = node.definition;
  for &required in &d.requires {
    let item = node.bind(required)?;
    if !state.contains(&item) { return Err(issue(&node.path, "missing state", item)); }
  }
  if d.rules.len() + d.parts.len() > OCCURRENCES { return Err(error(&node.path, "sibling limit", d.name)); }
  let mut groups = BTreeMap::new();
  for (part, child) in d.parts.iter().zip(&node.children) {
    groups.insert(part.name, (&part.after, check(child, state, env)?));
  }
  for rule in &d.rules { groups.insert(rule.name, (&rule.after, rule_group(node, rule, env)?)); }
  let mut pending = BTreeSet::new();
  for (&name, (deps, _)) in &groups {
    let path = format!("{}/{}", node.path, name);
    unique(&path, deps.iter().copied())?;
    for dep in *deps {
      if !groups.contains_key(dep) { return Err(error(&path, "unknown predecessor", dep)); }
    }
    pending.insert(name);
  }
  // Keep transitive predecessors: a deterministic tie-break alone must never
  // turn an ambiguous write into an apparently safe order.
  let mut before = BTreeMap::<&str, BTreeSet<&str>>::new();
  let mut result = Group::default();
  while !pending.is_empty() {
    let Some(name) = pending.iter().copied().find(|key| groups[key].0.iter().all(|d| before.contains_key(d)))
      else { return Err(error(&node.path, "ordering cycle", pending.first().unwrap())); };
    let (deps, group) = &groups[name];
    let mut ancestors = BTreeSet::new();
    for &dep in *deps {
      ancestors.insert(dep);
      ancestors.extend(&before[dep]);
    }
    for &other in before.keys() {
      if !ancestors.contains(other) && group.conflicts(&groups[other].1) {
        return Err(error(&node.path, "ambiguous access", &format!("{other}, {name}")));
      }
    }
    before.insert(name, ancestors);
    pending.remove(name);
    result.reads.extend(&group.reads);
    result.writes.extend(&group.writes);
    result.order.extend(group.order.iter().cloned());
  }
  Ok(result)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn alias_conflicts_need_real_order_not_a_lexical_tie_break() {
    let write = |name, role| Rule { name, after: vec![], trigger: Trigger::Tick, failure: Failure::Independent,
      behavior: Behavior::Native(Action { name: "set", arguments: vec![], reads: vec![],
        writes: vec![State::Component(role, "hp")], emits: vec![] }) };
    let mut defs = [Composition { name: "game", intent: "update health", roles: vec!["a", "b"],
      requires: vec![State::Component("a", "hp"), State::Component("b", "hp")],
      rules: vec![write("second", "b"), write("first", "a")], ..Default::default() }];
    let root = Instance { name: "world", target: "game", roles: vec![("a", "hero"), ("b", "hero")], ..Default::default() };
    let mut env = Environment { available: vec![State::Component("hero", "hp")], ..Default::default() };
    assert_eq!(validate(&defs, &[], &root, &env).unwrap_err(), error("world/second", "unsupported action group", "Independent"));
    env.support.push(Support { actions: vec!["set"], failure: Failure::Independent });
    assert_eq!(validate(&defs, &[], &root, &env).unwrap_err(), error("world", "ambiguous access", "first, second"));
    defs[0].rules[0].after.push("first");
    assert_eq!(validate(&defs, &[], &root, &env).unwrap().order, ["world/first", "world/second"]);
    defs[0].rules[1].after.push("second");
    assert_eq!(validate(&defs, &[], &root, &env).unwrap_err().reason, "ordering cycle");
  }
}
