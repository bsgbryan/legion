// SPDX-License-Identifier: MIT OR Apache-2.0
//! Public contract regression tests, independent of the mechanics example.
use Value::Number;
use legion_composition::*;
use std::time::{Duration, Instant};

fn definition(name: &str) -> Composition<'_> {
  Composition { name, intent: "exercise contract", ..Default::default() }
}
fn root() -> Instance<'static> {
  Instance { name: "world", target: "game", ..Default::default() }
}
fn part<'a>(name: &'a str, target: &'a str) -> Part<'a> {
  Part { name, target, ..Default::default() }
}
fn action(name: &str) -> Action<'_> {
  Action { name, arguments: vec![], reads: vec![], writes: vec![], emits: vec![] }
}
fn rule(name: &str) -> Rule<'_> {
  Rule {
    name,
    trigger: Trigger::Tick,
    after: vec![],
    failure: Failure::Independent,
    behavior: Behavior::Native(action("run")),
  }
}
fn env() -> Environment<'static> {
  Environment {
    support: vec![Support { actions: vec!["run"], failure: Failure::Independent }],
    ..Default::default()
  }
}
fn issue(path: &str, reason: &'static str, subject: &str) -> Diagnostic {
  Diagnostic { path: path.into(), reason, subject: subject.into() }
}

#[test]
fn parameter_errors_are_local_even_when_overridden() {
  let mut defs = [definition("game")];
  defs[0].parameters.push(Parameter { name: "n", domain: Domain::Range(i64::MIN, i64::MAX), default: None });
  let mut instance = root();
  for n in [i64::MIN, i64::MAX] {
    instance.values = vec![("n", Number(n))];
    assert_eq!(resolve(&defs, &[], &instance).unwrap().values["n"], Number(n));
  }
  for (values, reason, key) in [
    (vec![], "missing parameter", "n"),
    (vec![("x", Number(0))], "unknown parameter", "x"),
    (vec![("n", Value::Flag(true))], "invalid value", "n"),
    (vec![("n", Number(1)); 2], "duplicate name", "n"),
  ] {
    instance.values = values;
    assert_eq!(resolve(&defs, &[], &instance).unwrap_err(), issue("world", reason, key));
  }
  instance.values = vec![("n", Number(0))];
  defs[0].parameters[0].default = Some(Value::Flag(false));
  assert_eq!(resolve(&defs, &[], &instance).unwrap_err(), issue("world", "invalid default", "n"));
  defs[0].parameters[0].domain = Domain::Range(1, 0);
  assert_eq!(resolve(&defs, &[], &instance).unwrap_err(), issue("world", "invalid domain", "n"));
}

#[test]
fn child_bindings_do_not_mutate_a_shared_variant() {
  let mut defs = [definition("game"), definition("item")];
  defs[0].roles.push("hero");
  defs[1].roles.push("owner");
  defs[1].parameters.push(Parameter { name: "n", domain: Domain::Range(1, 3), default: Some(Number(1)) });
  let variants = [Variant { name: "red", definition: "item", values: vec![("n", Number(2))] }];
  defs[0].parts = vec![part("left", "red"), part("right", "red")];
  let mut instance = root();
  macro_rules! rejected {
    ($path:expr, $reason:expr, $key:expr) => {
      assert_eq!(resolve(&defs, &variants, &instance).unwrap_err(), issue($path, $reason, $key))
    };
  }
  rejected!("world", "missing role", "hero");
  instance.roles.push(("other", "player"));
  rejected!("world", "unknown role", "other");
  instance.roles[0].0 = "hero";
  rejected!("world/left", "missing role", "owner");
  defs[0].parts[0].roles.push(("owner", "other"));
  rejected!("world/left", "unknown parent role", "other");
  for p in &mut defs[0].parts {
    p.roles = vec![("owner", "hero")];
  }
  defs[0].parts[0].arguments.push(("n", Binding::From("absent")));
  rejected!("world/left", "unknown parent parameter", "absent");
  defs[0].parts[0].arguments[0].1 = Binding::Literal(Number(3));
  let tree = resolve(&defs, &variants, &instance).unwrap();
  assert_eq!(tree.children[0].values["n"], Number(3));
  assert_eq!(tree.children[1].values["n"], Number(2));
  assert_eq!(tree.children[1].roles["owner"], "player");
}

#[test]
fn namespace_is_global_but_only_selected_behavior_counts() {
  let mut defs = [definition("game"), definition("unused")];
  defs[1].cost.work = u64::MAX;
  defs[1].rules.push(rule("unused"));
  defs[1].parts.push(part("bad", "absent"));
  let plan = validate(&defs, &[], &root(), &env()).unwrap();
  assert!(plan.order.is_empty());
  assert_eq!(plan.cost, Cost::default());
  defs[0].parts.push(part("child", "absent"));
  assert_eq!(resolve(&defs, &[], &root()).unwrap_err(), issue("world/child", "unknown definition", "absent"));
  defs[0].rules.push(rule("child"));
  assert_eq!(resolve(&defs, &[], &root()).unwrap_err(), issue("world", "duplicate name", "child"));
  defs[1].name = "game";
  assert_eq!(resolve(&defs, &[], &root()).unwrap_err(), issue("definitions", "duplicate name", "game"));
}

#[test]
fn depth_counts_the_root() {
  let names: Vec<_> = (0..33).map(|i| i.to_string()).collect();
  let mut defs: Vec<_> = names.iter().map(|n| definition(n)).collect();
  let instance = Instance { target: "0", ..root() };
  for i in 0..31 {
    defs[i].parts.push(part("next", &names[i + 1]));
  }
  validate(&defs, &[], &instance, &env()).unwrap();
  defs[31].parts.push(part("next", "32"));
  assert_eq!(
    validate(&defs, &[], &instance, &env()).unwrap_err(),
    issue(&format!("world{}", "/next".repeat(32)), "depth limit", "32")
  );
}

#[test]
fn expansion_and_sibling_exhaustion_recover() {
  let names: Vec<_> = (0..257).map(|i| i.to_string()).collect();
  let mut defs = [definition("game"), definition("leaf")];
  defs[0].parts = names[..255].iter().map(|n| part(n, "leaf")).collect();
  for _ in 0..8 {
    defs[0].parts.push(part("extra", "leaf"));
    assert_eq!(
      validate(&defs, &[], &root(), &env()).unwrap_err(),
      issue("world/extra", "occurrence limit", "leaf")
    );
    defs[0].parts.pop();
    assert_eq!(validate(&defs, &[], &root(), &env()).unwrap().root.children.len(), 255);
  }
  defs[0].parts.clear();
  defs[0].rules = names.iter().map(|n| rule(n)).collect();
  assert_eq!(validate(&defs, &[], &root(), &env()).unwrap_err(), issue("world", "sibling limit", "game"));
  defs[0].rules.pop();
  assert_eq!(validate(&defs, &[], &root(), &env()).unwrap().order.len(), 256);
}

#[test]
fn nested_providers_are_bound_before_checking_requirements() {
  let mut defs = [definition("game"), definition("leaf")];
  defs[0].roles.push("actor");
  defs[0].requires.push(State::Component("actor", "hp"));
  defs[0].parts.push(Part { roles: vec![("who", "actor")], ..part("child", "leaf") });
  defs[1].roles.push("who");
  let instance = Instance { roles: vec![("actor", "hero")], ..root() };
  let mut target = env();
  let detail = "Component(\"hero\", \"hp\")";
  assert_eq!(validate(&defs, &[], &instance, &target).unwrap_err(), issue("world", "missing state", detail));
  defs[1].provides.push(State::Component("who", "hp"));
  validate(&defs, &[], &instance, &target).unwrap();
  target.available.push(State::Component("hero", "hp"));
  assert_eq!(
    validate(&defs, &[], &instance, &target).unwrap_err(),
    issue("world/child", "duplicate provider", detail)
  );
}

#[test]
fn rule_inputs_and_access_require_explicit_declarations() {
  let mut defs = [definition("game")];
  let mut target = env();
  let state = State::Resource("key");
  let mut run = action("run");
  run.emits.push("touch");
  run.arguments.push("count");
  defs[0].rules.push(Rule {
    trigger: Trigger::Event("touch"),
    behavior: Behavior::When { conditions: vec![("has", state)], actions: vec![run] },
    ..rule("open")
  });
  macro_rules! rejected {
    ($reason:expr, $key:expr) => {
      assert_eq!(validate(&defs, &[], &root(), &target).unwrap_err(), issue("world/open", $reason, $key))
    };
  }
  rejected!("unknown event", "touch");
  target.events.push("touch");
  rejected!("unknown predicate", "has");
  target.predicates.push("has");
  rejected!("undeclared access", "Resource(\"key\")");
  defs[0].provides.push(state);
  rejected!("unknown argument", "count");
  defs[0].rules[0].behavior = Behavior::When { conditions: vec![], actions: vec![] };
  rejected!("empty rule", "open");
}

#[test]
fn group_support_requires_exact_order_and_mode() {
  let mut defs = [definition("game")];
  defs[0].rules.push(Rule {
    behavior: Behavior::When { conditions: vec![], actions: vec![action("a"), action("b")] },
    ..rule("pair")
  });
  for mode in [Failure::Independent, Failure::Conditional, Failure::Atomic, Failure::BestEffort] {
    defs[0].rules[0].failure = mode;
    let mut target = Environment::default();
    for actions in [vec!["a"], vec!["b"], vec!["b", "a"]] {
      target.support.push(Support { actions, failure: mode });
    }
    target.support.push(Support {
      actions: vec!["a", "b"],
      failure: if mode == Failure::Atomic { Failure::Conditional } else { Failure::Atomic },
    });
    assert_eq!(
      validate(&defs, &[], &root(), &target).unwrap_err(),
      issue("world/pair", "unsupported action group", &format!("{mode:?}"))
    );
    target.support.push(Support { actions: vec!["a", "b"], failure: mode });
    validate(&defs, &[], &root(), &target).unwrap();
  }
  for effect in [
    Action { writes: vec![State::Resource("hp")], ..action("a") },
    Action { emits: vec!["hit"], ..action("a") },
  ] {
    defs[0].rules[0].behavior = Behavior::Native(effect);
    assert_eq!(
      validate(&defs, &[], &root(), &env()).unwrap_err(),
      issue("world/pair", "authoritative optional effect", "a")
    );
  }
}

#[test]
fn subtree_conflicts_need_a_path_and_independent_ties_are_stable() {
  let state = State::Resource("score");
  let mut defs = [definition("game"), definition("reader"), definition("writer")];
  defs[0].provides.push(state);
  defs[0].parts = vec![part("z", "writer"), part("a", "reader")];
  defs[0].rules = vec![rule("middle"), rule("free")];
  for d in &mut defs[1..] {
    d.requires.push(state);
  }
  defs[1].rules.push(Rule {
    behavior: Behavior::Native(Action { reads: vec![state], ..action("run") }),
    ..rule("read")
  });
  defs[2].rules.push(Rule {
    behavior: Behavior::Native(Action { writes: vec![state], ..action("run") }),
    ..rule("write")
  });
  assert_eq!(validate(&defs, &[], &root(), &env()).unwrap_err(), issue("world", "ambiguous access", "a, z"));
  defs[0].parts[1].after.push("middle");
  defs[0].rules[0].after.push("missing");
  assert_eq!(
    validate(&defs, &[], &root(), &env()).unwrap_err(),
    issue("world/middle", "unknown predecessor", "missing")
  );
  defs[0].rules[0].after[0] = "z";
  for _ in 0..2 {
    defs[0].parts.reverse();
    defs[0].rules.reverse();
    assert_eq!(
      validate(&defs, &[], &root(), &env()).unwrap().order,
      ["world/free", "world/z/write", "world/middle", "world/a/read"]
    );
  }
  defs[0].parts[0].after.push("a");
  assert_eq!(validate(&defs, &[], &root(), &env()).unwrap_err(), issue("world", "ordering cycle", "a"));
}

#[test]
fn costs_are_checked_per_occurrence_on_both_axes() {
  let mut defs = [definition("game"), definition("leaf")];
  defs[0].parts = vec![part("a", "leaf"), part("b", "leaf")];
  defs[1].cost = Cost { bytes: 1, work: 1 };
  let mut target = env();
  target.budget = Cost { bytes: 2, work: 2 };
  assert_eq!(validate(&defs, &[], &root(), &target).unwrap().cost, target.budget);
  for axis in ["bytes", "work"] {
    target.budget = if axis == "bytes" { Cost { bytes: 1, work: 2 } } else { Cost { bytes: 2, work: 1 } };
    assert_eq!(
      validate(&defs, &[], &root(), &target).unwrap_err(),
      issue("world/b", "budget exceeded", axis)
    );
    target.budget = Cost { bytes: u64::MAX, work: u64::MAX };
    defs[0].cost =
      if axis == "bytes" { Cost { bytes: u64::MAX, work: 0 } } else { Cost { bytes: 0, work: u64::MAX } };
    assert_eq!(validate(&defs, &[], &root(), &target).unwrap_err(), issue("world/a", "cost overflow", axis));
    defs[0].cost = Cost::default();
  }
}

#[test]
fn repeated_recovery_budget() {
  let mut defs = [definition("game"), definition("leaf")];
  defs[0].parts = vec![part("a", "leaf"), part("b", "leaf")];
  defs[1].rules.push(rule("update"));
  let target = env();
  let missing = Environment::default();
  let expected = issue("world/a/update", "unsupported action group", "Independent");
  let start = Instant::now();
  for _ in 0..1000 {
    assert_eq!(validate(&defs, &[], &root(), &missing).unwrap_err(), expected);
    assert_eq!(validate(&defs, &[], &root(), &target).unwrap().order, ["world/a/update", "world/b/update"]);
  }
  let elapsed = start.elapsed();
  eprintln!("1,000 rejected + recovered validations: {elapsed:?}");
  assert!(elapsed < Duration::from_secs(3));
}
