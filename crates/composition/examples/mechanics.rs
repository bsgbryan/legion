// SPDX-License-Identifier: MIT OR Apache-2.0
//! Validate four contracts, then check their intended outcomes independently.
//! The reference functions are not an interpreter or generated game code.

use legion_composition::{*, Failure::*, State::*, Value::Number};

type S = State<'static>;
const HEALTH: S = Component("player", "health");
const CRYSTAL: S = Component("crystal", "present");
const KEYS: S = Component("player", "keys");
const LOCK: S = Component("door", "locked");
const BOOST: S = Component("player", "boost_until");
const GOLD: S = Component("buyer", "gold");
const TILL: S = Component("seller", "gold");
const WEAPON: S = Component("buyer", "durability");

fn action(name: &'static str, arguments: &[&'static str], writes: &[S]) -> Action<'static> {
  Action { name, arguments: arguments.to_vec(), reads: writes.to_vec(), writes: writes.to_vec(), emits: vec![] }
}

fn rule(name: &'static str, event: &'static str, failure: Failure,
        conditions: Vec<(&'static str, S)>, actions: Vec<Action<'static>>) -> Rule<'static> {
  Rule { name, trigger: Trigger::Event(event), after: vec![], failure, behavior: Behavior::When { conditions, actions } }
}

fn quantity(name: &'static str, max: i64) -> Parameter<'static> {
  Parameter { name, domain: Domain::Range(1, max), default: None }
}

fn crystal() -> Composition<'static> {
  let mut grant = action("raise_max", &["amount"], &[HEALTH]);
  grant.emits.push("collected");
  let mut sparkle = rule("sparkle", "collected", BestEffort, vec![], vec![action("flash", &[], &[])]);
  sparkle.after.push("collect");
  Composition {
    name: "Pickup", intent: "Raise maximum, not current health, once per saved crystal",
    roles: vec!["player", "crystal"], parameters: vec![quantity("amount", 100)],
    requires: vec![HEALTH, CRYSTAL, Resource("collected_ids")],
    rules: vec![rule("collect", "contact", Atomic, vec![("available", CRYSTAL), ("fits", HEALTH)],
      vec![grant, action("consume", &[], &[CRYSTAL, Resource("collected_ids")])]), sparkle],
    assurance: Assurance { constraints: vec!["single eligible player; reserve removal before granting"],
      guarantees: vec!["exact increase and saved consumption or neither"], evidence: vec!["crystal_checks"] },
    cost: Cost { bytes: 16, work: 3 }, ..Default::default()
  }
}

fn door() -> Composition<'static> {
  Composition {
    name: "LockedDoor", intent: "Unlock with a silver key; movement requires another press",
    roles: vec!["player", "door"], requires: vec![LOCK, KEYS],
    rules: vec![rule("unlock", "interact", Atomic, vec![("locked", LOCK), ("has_silver", KEYS)],
      vec![action("spend_key", &[], &[KEYS]), action("unlock", &[], &[LOCK])])],
    cost: Cost { bytes: 8, work: 2 }, ..Default::default()
  }
}

fn potion() -> Composition<'static> {
  let mut drink = rule("drink", "use", Conditional, vec![("clock_fits", Resource("tick"))],
    vec![action("refresh", &["ticks"], &[BOOST])]);
  drink.after.push("expire");
  let mut expire = action("expire", &[], &[BOOST]);
  expire.reads.push(Resource("tick"));
  Composition {
    name: "Haste", intent: "Refresh one 25% bonus; expire before a new drink on the same tick",
    roles: vec!["player"], requires: vec![BOOST, Resource("tick")], parameters: vec![quantity("ticks", 500)],
    rules: vec![drink, Rule { name: "expire", trigger: Trigger::Tick, failure: Independent,
      after: vec![], behavior: Behavior::Native(expire) }],
    cost: Cost { bytes: 8, work: 2 }, ..Default::default()
  }
}

fn blacksmith() -> Composition<'static> {
  Composition {
    name: "Repair", intent: "Transfer one coin and restore ten durability only while open",
    roles: vec!["buyer", "seller"], requires: vec![GOLD, TILL, WEAPON, Resource("shop")],
    rules: vec![rule("trade", "request", Atomic, vec![("open", Resource("shop")), ("affordable", GOLD),
      ("damaged", WEAPON)], vec![action("pay", &[], &[GOLD, TILL]), action("repair", &[], &[WEAPON])])],
    cost: Cost { bytes: 16, work: 2 }, ..Default::default()
  }
}

fn village() -> Composition<'static> {
  let mut boost = Part { name: "potion", target: "Haste", roles: vec![("player", "hero")], ..Default::default() };
  boost.arguments.push(("ticks", Binding::Literal(Number(500))));
  Composition {
    name: "Village", intent: "Combine four independent interactions", roles: vec!["hero", "smith", "gate", "gem"],
    parts: vec![boost,
      Part { name: "shop", target: "Repair", roles: vec![("buyer", "hero"), ("seller", "smith")], ..Default::default() },
      Part { name: "door", target: "LockedDoor", roles: vec![("player", "hero"), ("door", "gate")], ..Default::default() },
      Part { name: "pickup", target: "RedCrystal", roles: vec![("player", "hero"), ("crystal", "gem")], ..Default::default() }],
    ..Default::default()
  }
}

fn environment() -> Environment<'static> {
  Environment {
    available: vec![Component("player1", "health"), Component("player1", "gold"), Component("player1", "keys"),
      Component("player1", "boost_until"), Component("player1", "durability"), Component("smith1", "gold"),
      Component("gate1", "locked"), Component("gem1", "present"), Resource("collected_ids"), Resource("shop"), Resource("tick")],
    events: vec!["contact", "collected", "interact", "use", "request"],
    predicates: vec!["available", "fits", "locked", "has_silver", "clock_fits", "open", "affordable", "damaged"],
    support: vec![Support { actions: vec!["raise_max", "consume"], failure: Atomic },
      Support { actions: vec!["flash"], failure: BestEffort }, Support { actions: vec!["spend_key", "unlock"], failure: Atomic },
      Support { actions: vec!["expire"], failure: Independent }, Support { actions: vec!["refresh"], failure: Conditional },
      Support { actions: vec!["pay", "repair"], failure: Atomic }],
    budget: Cost { bytes: 48, work: 9 },
  }
}

fn crystal_checks() {
  let collect = |(hp, max, present): (u8, u8, bool), reserved| {
    if present && reserved && max <= 90 { (hp, max + 10, false) } else { (hp, max, present) }
  };
  let start = (3, 10, true);
  assert_eq!(collect(start, false), start);
  let saved = collect(start, true);
  assert_eq!(saved, (3, 20, false));
  assert_eq!(collect(saved, true), saved);
  assert_eq!(collect((80, 95, true), true), (80, 95, true));
}

fn other_checks() {
  let unlock = |locked: bool, keys: u8| if locked && keys > 0 { (false, keys - 1) } else { (locked, keys) };
  assert_eq!(unlock(true, 0), (true, 0));
  assert_eq!(unlock(true, 2), (false, 1));
  assert_eq!(unlock(false, 1), (false, 1));
  let speed = |last_drink: u64, now| if last_drink.checked_add(500).is_some_and(|end| now < end) { 125 } else { 100 };
  assert_eq!([speed(0, 499), speed(0, 500), speed(250, 500), speed(250, 750)], [125, 100, 125, 100]);
  let repair = |(buyer, seller, durability): (u8, u8, u8), open: bool| {
    if open && buyer > 0 && seller < u8::MAX && durability <= 90 {
      (buyer - 1, seller + 1, durability + 10)
    } else { (buyer, seller, durability) }
  };
  for invalid in [(0, 1, 80), (1, 255, 80), (1, 1, 100)] { assert_eq!(repair(invalid, true), invalid); }
  assert_eq!(repair((1, 1, 80), false), (1, 1, 80));
  assert_eq!(repair((1, 1, 80), true), (0, 2, 90));
}

fn main() {
  let defs = [village(), crystal(), door(), potion(), blacksmith()];
  let variants = [Variant { name: "RedCrystal", definition: "Pickup", values: vec![("amount", Number(10))] }];
  let root = Instance { name: "town", target: "Village", values: vec![],
    roles: vec![("hero", "player1"), ("smith", "smith1"), ("gate", "gate1"), ("gem", "gem1")] };
  let env = environment();
  let plan = validate(&defs, &variants, &root, &env).unwrap();
  assert_eq!(plan.cost, env.budget);
  assert_eq!(plan.order, ["town/door/unlock", "town/pickup/collect", "town/pickup/sparkle",
    "town/potion/expire", "town/potion/drink", "town/shop/trade"]);
  println!("{plan:#?}", plan = plan.order);
  for (i, path, reason) in [(0, "town/pickup/collect", "unsupported action group"),
                            (1, "town/door", "missing state"), (2, "town/potion", "ambiguous access"),
                            (3, "town/shop", "missing state")] {
    let mut bad = defs.clone();
    let mut target = env.clone();
    match i {
      0 => target.support[0].failure = Conditional,
      1 => target.available.retain(|s| *s != Component("player1", "keys")),
      2 => bad[3].rules[0].after.clear(),
      _ => target.available.retain(|s| *s != Resource("shop")),
    }
    let err = validate(&bad, &variants, &root, &target).unwrap_err();
    assert_eq!((err.path.as_str(), err.reason), (path, reason));
    println!("Rejected {path}: {reason}");
  }
  crystal_checks();
  other_checks();
}
