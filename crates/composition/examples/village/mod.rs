// SPDX-License-Identifier: MIT OR Apache-2.0
//! Shared Phase 24 example contracts and host facts.
use crate::{*, Failure::*, State::*};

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

/// One-time maximum health pickup with saved consumption.
pub fn crystal() -> Composition<'static> {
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

/// Silver-key gate with atomic unlocking.
pub fn door() -> Composition<'static> {
  Composition {
    name: "LockedDoor", intent: "Unlock with a silver key; movement requires another press",
    roles: vec!["player", "door"], requires: vec![LOCK, KEYS],
    rules: vec![rule("unlock", "interact", Atomic, vec![("locked", LOCK), ("has_silver", KEYS)],
      vec![action("spend_key", &[], &[KEYS]), action("unlock", &[], &[LOCK])])],
    cost: Cost { bytes: 8, work: 2 }, ..Default::default()
  }
}

/// Timed haste with refresh and expiry ordering.
pub fn potion() -> Composition<'static> {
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

/// Conditional shop access and atomic payment for repairs.
pub fn blacksmith() -> Composition<'static> {
  Composition {
    name: "Repair", intent: "Transfer one coin and restore ten durability only while open",
    roles: vec!["buyer", "seller"], requires: vec![GOLD, TILL, WEAPON, Resource("shop")],
    rules: vec![rule("trade", "request", Atomic, vec![("open", Resource("shop")), ("affordable", GOLD),
      ("damaged", WEAPON)], vec![action("pay", &[], &[GOLD, TILL]), action("repair", &[], &[WEAPON])])],
    cost: Cost { bytes: 16, work: 2 }, ..Default::default()
  }
}

/// Host facts and budgets for the single-gate village example.
pub fn environment() -> Environment<'static> {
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
