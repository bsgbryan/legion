// SPDX-License-Identifier: MIT OR Apache-2.0
//! Offline village build. The example IDs and immutable revision labels are fixtures.
mod village;
use legion_composition::{catalog::*, game::*, identity::*, locking::*, source::Document, targets::*, *};
use std::collections::BTreeMap;

fn main() {
  let mut docs = BTreeMap::from([
    ("Game.legion", Document::parse("Game.legion", include_str!("village/Game.legion")).unwrap()),
    ("scene.legion", Document::parse("scene.legion", include_str!("village/scene.legion")).unwrap()),
  ]);
  let project = Project::read("Game.legion", &docs).unwrap();
  let mut defs = [village::crystal(), village::door(), village::potion(), village::blacksmith()];
  for d in &mut defs {
    d.assurance.evidence.push("village contract checks");
  }
  let entries: Vec<_> = defs
    .iter()
    .map(|d| {
      let mut e = Entry::new("village", d);
      e.claims = Claims {
        origin: "Legion village fixture",
        targets: vec![Target::Native, Target::Wasm],
        deterministic: true,
        code_bytes: Some(64),
        ..Default::default()
      };
      e
    })
    .collect();
  let catalog = Catalog::build(&entries, &["village"]).unwrap();
  let id = |n: u128| Id::from_bytes(n.to_be_bytes()).unwrap();
  let packages: Vec<_> = (1..=4)
    .map(|n| Package {
      id: id(n),
      revision: Revision(id(256 + n)),
      implementation: Revision(id(512 + n)),
      dependencies: vec![],
    })
    .collect();
  let contracts: Vec<_> =
    packages.iter().zip(&defs).map(|(p, d)| Contract { package: p.clone(), definition: d }).collect();
  let lock = Lock::parse(include_str!("village/Game.lock")).unwrap();
  lock.verify(&project.roots(), &packages).unwrap();
  let mut env = village::environment();
  env.available.extend([State::Component("player2", "keys"), State::Component("gate2", "locked")]);
  env.budget = Cost { bytes: 56, work: 11 };
  let game = project.build(&lock, &contracts, &env).unwrap();
  assert_eq!(game.cost, env.budget);
  assert_eq!(game.order.len(), 7);
  let bytes = manifest::encode(&game).unwrap();
  let restored = decode::checked(&bytes, &game).unwrap();
  assert_eq!(manifest::encode(&restored).unwrap(), bytes);
  println!(
    "Village: {} packages, {} occurrences, {} rules, {} manifest bytes",
    packages.len(),
    restored.occurrences.len(),
    restored.order.len(),
    bytes.len()
  );
  let edit = docs["Game.legion"].replace("variant red_crystal", "value.amount", Value::Number(12)).unwrap();
  docs.insert("Game.legion", Document::parse("Game.legion", &edit).unwrap());
  let tweaked = Project::read("Game.legion", &docs).unwrap().build(&lock, &contracts, &env).unwrap();
  assert_ne!(game, tweaked);
  for target in [Target::Native, Target::Wasm] {
    let approvals = contracts
      .iter()
      .map(|c| Approval {
        package: c.package.clone(),
        entry: catalog.named(c.definition.name).unwrap(),
        content: if c.package.id == id(1) { vec!["amount"] } else { vec![] },
      })
      .collect();
    let mut host = Host { target, approvals, permissions: vec![], code_limit: 256, environment: env.clone() };
    assert_eq!(host.plan(&restored).unwrap().code_bytes, 256);
    assert_eq!(host.classify(&game, &tweaked), Ok(Change::Content));
    host.approvals[0].content.clear();
    assert_eq!(host.classify(&game, &tweaked), Ok(Change::Recompile));
    host.approvals[0].package.revision = Revision(id(999));
    assert_eq!(host.plan(&game), Err("stale approval"));
  }
  let invalid =
    docs["Game.legion"].replace("variant red_crystal", "value.amount", Value::Number(101)).unwrap();
  docs.insert("Game.legion", Document::parse("Game.legion", &invalid).unwrap());
  assert_eq!(
    Project::read("Game.legion", &docs).unwrap().build(&lock, &contracts, &env),
    Err("invalid value")
  );
}
