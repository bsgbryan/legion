// SPDX-License-Identifier: MIT OR Apache-2.0
//! Public Phase 26 build pipeline: synthetic source through pinned target plans.
#![deny(warnings, clippy::all, missing_docs)]

use legion_composition::{
  Action, Behavior, Composition, Cost, Environment, Failure, Part, Rule, State, Support, Trigger,
  catalog::{Claims, Entry, Target},
  decode::{checked, decode},
  game::{Contract, Game, Project},
  identity::{Id, Revision},
  locking::{Lock, Package},
  manifest::encode,
  source::Document,
  targets::{Approval, Host},
};
use std::{
  collections::BTreeMap,
  fmt::Write,
  time::{Duration, Instant},
};

fn id(n: u128) -> Id {
  Id::from_bytes(n.to_be_bytes()).unwrap()
}

fn package(n: u128) -> Package {
  Package {
    id: id(n),
    revision: Revision(id(100 + n)),
    implementation: Revision(id(200 + n)),
    dependencies: vec![],
  }
}

fn project(instances: impl IntoIterator<Item = u128>) -> Result<Project, &'static str> {
  let root = format!("[game]\nformat=1\nid=\"{}\"\ntick=60\ninclude.scene=\"scene\"", id(10));
  let mut scene = String::new();
  for (alias, n) in instances.into_iter().enumerate() {
    writeln!(scene, "[instance unit{alias}]\nid=\"{}\"\npackage=\"{}\"", id(1000 + n), id(1)).unwrap();
  }
  let docs = BTreeMap::from([
    ("root", Document::parse("root", &root).unwrap()),
    ("scene", Document::parse("scene", &scene).unwrap()),
  ]);
  Project::read("root", &docs)
}

fn pulse() -> Composition<'static> {
  let mut definition = Composition {
    name: "Pulse",
    intent: "Observe one clock tick",
    cost: Cost { bytes: 8, work: 1 },
    requires: vec![State::Resource("clock")],
    rules: vec![Rule {
      name: "sample",
      trigger: Trigger::Tick,
      after: vec![],
      failure: Failure::Independent,
      behavior: Behavior::Native(Action {
        name: "observe",
        arguments: vec![],
        reads: vec![State::Resource("clock")],
        writes: vec![],
        emits: vec![],
      }),
    }],
    ..Default::default()
  };
  definition.assurance.evidence.push("synthetic clock checks");
  definition
}

fn environment() -> Environment<'static> {
  Environment {
    available: vec![State::Resource("clock")],
    support: vec![Support { actions: vec!["observe"], failure: Failure::Independent }],
    budget: Cost { bytes: 2040, work: 255 },
    ..Default::default()
  }
}

fn build(instances: impl IntoIterator<Item = u128>) -> Game {
  let source = project(instances).unwrap();
  assert_eq!(source.roots(), [id(1)]);
  let pin = package(1);
  let lock = Lock::resolve(&source.roots(), std::slice::from_ref(&pin)).unwrap();
  let accepted = Lock::parse(&lock.render()).unwrap();
  let contracts = [Contract { package: pin, definition: &pulse() }];
  source.build(&accepted, &contracts, &environment()).unwrap()
}

#[test]
fn maximum_width_is_reproducible_after_overflow() {
  // Host debug regression ceilings, not a target frame-time or heap estimate.
  let start = Instant::now();
  let game = build((1..=255).rev());
  let bytes = encode(&game).unwrap();
  let restored = checked(&bytes, &game).unwrap();
  let elapsed = start.elapsed();
  eprintln!(
    "255 occurrences: source through checked decode {elapsed:?}, {} manifest bytes, {} lock bytes",
    bytes.len(),
    game.lock.render().len()
  );
  assert!(elapsed < Duration::from_secs(5));
  assert!(bytes.len() <= 24 * 1024);
  assert!(game.lock.render().len() <= 128);
  assert_eq!(game.cost, Cost { bytes: 2040, work: 255 });
  assert_eq!(game.lock.packages().count(), 1);
  assert_eq!(game.occurrences.len(), 255);
  assert_eq!(game.order.len(), 255);
  for (i, item) in game.occurrences.iter().enumerate() {
    assert_eq!(item.id, id(1001 + i as u128));
    assert_eq!(item.package, id(1));
    assert_eq!(game.order[i], format!("game/{}/sample", item.id));
  }
  assert_eq!(project(1..=256).unwrap_err(), "occurrence limit");
  let rebuilt = build(1..=255);
  assert_eq!(rebuilt, restored);
  assert_eq!(encode(&rebuilt).unwrap(), bytes);
  let mut unordered = rebuilt;
  unordered.occurrences.swap(0, 1);
  assert_eq!(encode(&unordered), Err("occurrence order"));
}

#[test]
fn target_plans_charge_shared_code_once_and_require_authority() {
  let game = build(1..=255);
  let definition = pulse();
  let mut entry = Entry::new("fixture", &definition);
  entry.claims = Claims {
    origin: "synthetic",
    targets: vec![Target::Native, Target::Wasm],
    deterministic: true,
    permissions: vec!["clock"],
    code_bytes: Some(64),
    ..Default::default()
  };
  for target in [Target::Native, Target::Wasm] {
    let mut host = Host {
      target,
      approvals: vec![Approval { package: package(1), entry: &entry, content: vec![] }],
      permissions: vec![],
      code_limit: 63,
      environment: environment(),
    };
    assert_eq!(host.plan(&game), Err("permission required"));
    host.permissions.push("clock");
    assert_eq!(host.plan(&game), Err("code limit"));
    host.code_limit = 64;
    let plan = host.plan(&game).unwrap();
    assert_eq!(plan.target, target);
    assert_eq!(plan.packages, [id(1)]);
    assert_eq!(plan.code_bytes, 64);
    host.approvals[0].package.implementation = Revision(id(999));
    assert_eq!(host.plan(&game), Err("stale approval"));
  }
}

#[test]
fn nested_parts_need_direct_exact_pins() {
  let source = project([1]).unwrap();
  let wrapper = Composition {
    name: "Meter",
    intent: "Sample a nested clock",
    parts: vec![Part { name: "sensor", target: "Pulse", ..Default::default() }],
    cost: Cost { bytes: 4, work: 2 },
    ..Default::default()
  };
  let mut parent = package(1);
  let child = package(2);
  let unpinned = Lock::resolve(&source.roots(), std::slice::from_ref(&parent)).unwrap();
  let mut contracts = [
    Contract { package: child.clone(), definition: &pulse() },
    Contract { package: parent.clone(), definition: &wrapper },
  ];
  let env = environment();
  assert_eq!(source.build(&unpinned, &contracts, &env), Err("unpinned part"));
  parent.dependencies.push(child.id);
  contracts[1].package = parent.clone();
  let lock = Lock::resolve(&source.roots(), &[child.clone(), parent.clone()]).unwrap();
  assert_eq!(lock.render(), Lock::resolve(&source.roots(), &[parent, child]).unwrap().render());
  let game = source.build(&lock, &contracts, &env).unwrap();
  assert_eq!(game.order, [format!("game/{}/sensor/sample", id(1001))]);
  assert_eq!(game.cost, Cost { bytes: 12, work: 3 });
  let restored = checked(&encode(&game).unwrap(), &game).unwrap();
  restored.verify(&contracts, &env).unwrap();
  contracts[0].package.revision = Revision(id(999));
  assert_eq!(source.build(&lock, &contracts, &env), Err("lock mismatch"));
  assert_eq!(restored.verify(&contracts, &env), Err("lock mismatch"));
}

#[test]
fn resource_exhaustion_and_unordered_writes_are_not_valid_plans() {
  let source = project([1, 2]).unwrap();
  let lock = Lock::resolve(&source.roots(), &[package(1)]).unwrap();
  let mut env = environment();
  let mut definition = pulse();
  let attempt = |d: &Composition<'_>, e: &Environment<'_>| {
    source.build(&lock, &[Contract { package: package(1), definition: d }], e)
  };
  env.available.clear();
  assert_eq!(attempt(&definition, &env), Err("missing state"));
  env.available.push(State::Resource("clock"));
  for budget in [Cost { bytes: 15, work: 2 }, Cost { bytes: 16, work: 1 }] {
    env.budget = budget;
    assert_eq!(attempt(&definition, &env), Err("budget exceeded"));
  }
  env.budget = Cost { bytes: 16, work: 2 };
  assert_eq!(attempt(&definition, &env).unwrap().cost, env.budget);
  let Behavior::Native(action) = &mut definition.rules[0].behavior else { unreachable!() };
  action.writes.push(State::Resource("clock"));
  assert_eq!(attempt(&definition, &env), Err("ambiguous access"));
}

#[test]
fn canonical_bytes_do_not_prove_semantic_agreement() {
  let accepted = build([1, 2]);
  let contracts = [Contract { package: package(1), definition: &pulse() }];
  let mut reordered = accepted.clone();
  reordered.order.reverse();
  let mut undercharged = accepted.clone();
  undercharged.cost.work -= 1;
  for changed in [reordered, undercharged] {
    let bytes = encode(&changed).unwrap();
    let decoded = decode(&bytes).unwrap();
    assert_eq!(decoded, changed);
    assert_eq!(decoded.verify(&contracts, &environment()), Err("requirements mismatch"));
    assert_eq!(checked(&bytes, &accepted), Err("manifest differs from accepted game"));
  }
}

#[test]
fn framing_and_every_truncated_prefix_fail_closed() {
  let game = build(1..=255);
  let bytes = encode(&game).unwrap();
  for end in 0..bytes.len() {
    assert!(decode(&bytes[..end]).is_err(), "accepted prefix of {end} bytes");
  }
  // LG26 v1: 32-byte header, then four (kind, offset, length) directory entries.
  for (offset, word, reason) in [
    (0, 0_u32, "invalid manifest magic"),
    (4, 2, "unsupported manifest version"),
    (4, 0x0001_0001, "unsupported required features"),
    (8, u32::MAX, "manifest length mismatch"),
    (12, 5, "invalid section count"),
    (32, 2, "unexpected section kind"),
    (36, 79, "invalid section offset"),
    (40, u32::MAX, "truncated manifest"),
    (48, 99, "invalid section offset"),
    (48, 101, "invalid section offset"),
  ] {
    let mut bad = bytes.clone();
    bad[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    assert_eq!(decode(&bad), Err(reason), "word at {offset}");
  }
  let mut extra = bytes.clone();
  extra.push(0);
  let length = u32::try_from(extra.len()).unwrap();
  extra[8..12].copy_from_slice(&length.to_le_bytes());
  assert_eq!(decode(&extra), Err("trailing bytes"));
  assert_eq!(checked(&bytes, &game).unwrap(), game);
}

#[test]
fn single_byte_changes_never_alias_the_accepted_game() {
  let game = build([1, 2]);
  let mut bytes = encode(&game).unwrap();
  let mut canonical = 0;
  for offset in 0..bytes.len() {
    for mask in [1, 0x80, 0xff] {
      bytes[offset] ^= mask;
      match decode(&bytes) {
        Ok(other) => {
          assert_ne!(other, game, "offset {offset}, mask {mask}");
          assert_eq!(encode(&other).unwrap(), bytes);
          assert_eq!(checked(&bytes, &game), Err("manifest differs from accepted game"));
          canonical += 1;
        }
        Err(reason) => assert_eq!(checked(&bytes, &game), Err(reason)),
      }
      bytes[offset] ^= mask;
    }
  }
  assert!(canonical > 0 && canonical < 3 * bytes.len());
  assert_eq!(checked(&bytes, &game).unwrap(), game);
}

#[test]
fn valid_instance_cannot_mask_invalid_variant() {
  use legion_composition::{Domain, Parameter};
  let text = format!(
    r#"[game]
format=1
id="{}"
tick=60
[variant boost]
id="{}"
package="{}"
value.factor=9
[instance use]
id="{}"
variant="{}"
value.factor=2"#,
    id(10),
    id(11),
    id(1),
    id(12),
    id(11)
  );
  let docs = BTreeMap::from([("root", Document::parse("root", &text).unwrap())]);
  let project = Project::read("root", &docs).unwrap();
  let pin = package(1);
  let lock = Lock::resolve(&project.roots(), std::slice::from_ref(&pin)).unwrap();
  let mut d = pulse();
  d.parameters.push(Parameter { name: "factor", domain: Domain::Range(1, 4), default: None });
  let contracts = [Contract { package: pin, definition: &d }];
  assert_eq!(project.build(&lock, &contracts, &environment()), Err("invalid variant value"));
}
