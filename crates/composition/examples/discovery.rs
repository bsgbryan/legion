// SPDX-License-Identifier: MIT OR Apache-2.0
//! Seven authoring requests over village contracts. Host support is illustrative.
mod village;
use legion_composition::{Value::*, catalog::*, *};

fn main() {
  let mut pickup = village::crystal();
  pickup.parameters[0].default = Some(Number(10));
  let mut haste = village::potion();
  haste.name = "ScaledHaste";
  haste.intent = "Refresh one nonstacking configurable bonus";
  haste.parameters.push(Parameter { name: "factor", domain: Domain::Range(2, 4), default: None });
  let Behavior::When { actions, .. } = &mut haste.rules[0].behavior else { unreachable!() };
  actions[0].name = "scaled_refresh";
  actions[0].arguments.push("factor");
  let mut gate = village::door();
  gate.name = "KeyedGate";
  gate.intent = "Spend the configured key and unlock together";
  gate.parameters.push(Parameter {
    name: "key",
    domain: Domain::Choices(vec!["silver", "gold"]),
    default: Some(Choice("silver")),
  });
  let Behavior::When { conditions, actions } = &mut gate.rules[0].behavior else { unreachable!() };
  // The new group itself must check the selected key, not the old silver-only predicate.
  conditions.retain(|(name, _)| *name != "has_silver");
  actions[0].name = "require_and_spend";
  actions[0].arguments.push("key");
  let slow = Composition {
    name: "Slow",
    intent: "Permanently reduce speed on contact",
    roles: vec!["player"],
    requires: vec![State::Component("player", "speed")],
    cost: Cost { bytes: 4, work: 1 },
    rules: vec![Rule {
      name: "slow",
      trigger: Trigger::Event("contact"),
      after: vec![],
      failure: Failure::Independent,
      behavior: Behavior::Native(Action {
        name: "slow",
        arguments: vec![],
        reads: vec![],
        writes: vec![State::Component("player", "speed")],
        emits: vec![],
      }),
    }],
    ..Default::default()
  };
  let mut defs = [
    pickup,
    village::potion(),
    haste,
    village::door(),
    gate,
    village::blacksmith(),
    slow,
    Composition { name: "LocalUpgrade", intent: "Session-only defense upgrade", ..Default::default() },
    Composition { name: "Checkpoint", intent: "Request host storage", ..Default::default() },
  ];
  for d in &mut defs {
    d.assurance.evidence.push("discovery example assertions (contract only)");
  }
  let effects = [
    "max-health",
    "refresh",
    "refresh",
    "unlock",
    "unlock",
    "repair",
    "permanent-slow",
    "defense",
    "checkpoint",
  ];
  let mut entries: Vec<_> = defs
    .iter()
    .zip(effects)
    .map(|(d, effect)| {
      let mut e = Entry::new("village", d);
      e.claims = Claims {
        effects: vec![effect],
        targets: vec![Target::Native],
        deterministic: true,
        origin: "Legion village fixture",
        code_bytes: Some(32),
        ..Default::default()
      };
      e
    })
    .collect();
  entries[0].aliases.push("Heart Container");
  entries[0].claims.effects.push("saved");
  entries[7].claims.excludes.push("saved");
  entries[8].claims.permissions.push("hos.storage");
  let catalog = Catalog::build(&entries, &["village"]).unwrap();
  let mut environment = village::environment();
  environment.available.push(State::Component("player1", "speed"));
  environment.support.extend([
    Support { actions: vec!["scaled_refresh"], failure: Failure::Conditional },
    Support { actions: vec!["require_and_spend", "unlock"], failure: Failure::Atomic },
    Support { actions: vec!["slow"], failure: Failure::Independent },
  ]);
  let ctx = Context {
    target: Target::Native,
    environment,
    reviewed: entries.iter().map(Entry::key).collect(),
    permissions: vec![],
    linked: vec![],
    code_budget: 128,
  };
  let ask = |name: &str, need| {
    let report = catalog.propose(&need, &ctx, Limits { width: 2, ..Default::default() }).unwrap();
    assert!(!report.incomplete);
    println!(
      "{name}: {:?}; gaps: {:?}; blocked: {:?}",
      report.solutions.iter().map(|s| &s.roots).collect::<Vec<_>>(),
      report.partial.iter().map(|p| &p.assessment.missing).collect::<Vec<_>>(),
      report.rejected
    );
    report
  };
  let hero = ("player", "player1");
  let heart =
    Need { effects: vec!["max-health"], roles: vec![hero, ("crystal", "gem1")], ..Default::default() };
  let found = catalog.search(&Query { term: Some("Heart Container"), ..Default::default() }).unwrap();
  assert_eq!(found[0].1, Match::Alias);
  let reference = ask("Heart container", heart.clone());
  assert_eq!(reference.solutions[0].roots, [found[0].0.key()]);
  assert!(!reference.solutions[0].assessment.configured);
  // This example assumes 50 logical ticks per second, never wall time.
  let mushroom = ask(
    "Mushroom",
    Need {
      effects: vec!["refresh"],
      roles: vec![hero],
      values: vec![("ticks", Number(500)), ("factor", Number(2))],
      ..Default::default()
    },
  );
  assert_eq!(mushroom.solutions[0].roots, [("village", "ScaledHaste")]);
  assert!(mushroom.solutions[0].assessment.configured);
  assert_eq!(mushroom.rejected[0].1.subject, "factor");
  let gold = ask(
    "Gold key",
    Need {
      effects: vec!["unlock"],
      roles: vec![hero, ("door", "gate1")],
      values: vec![("key", Choice("gold"))],
      ..Default::default()
    },
  );
  assert_eq!(gold.solutions[0].roots, [("village", "KeyedGate")]);
  assert_eq!(gold.rejected[0].1.subject, "key");
  let smith = ask(
    "Blacksmith",
    Need {
      effects: vec!["repair", "remove-curse"],
      roles: vec![("buyer", "player1"), ("seller", "smith1")],
      ..Default::default()
    },
  );
  assert!(smith.solutions.is_empty());
  assert_eq!(smith.partial[0].assessment.missing, ["remove-curse"]);
  let curse = ask(
    "Cursed crystal (independent effects)",
    Need { effects: vec!["max-health", "permanent-slow"], ..heart },
  );
  assert_eq!(curse.solutions[0].roots, [("village", "Pickup"), ("village", "Slow")]);
  let saved = ask("Persistent defense", Need { effects: vec!["defense", "saved"], ..Default::default() });
  assert!(saved.solutions.is_empty());
  assert!(saved.rejected.iter().any(|(_, d)| d.reason == "excluded requirement"));
  let privileged = ask("Checkpoint", Need { effects: vec!["checkpoint"], ..Default::default() });
  assert!(privileged.solutions.is_empty());
  assert_eq!(privileged.rejected[0].1.reason, "permission required");
  assert!(ctx.permissions.is_empty());
}
