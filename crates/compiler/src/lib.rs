// SPDX-License-Identifier: MIT OR Apache-2.0
//! Offline village specialization. No plugin loading or execution of project text.
#![forbid(unsafe_code)]
pub mod river;
use legion_authoring::{
  Files, Result,
  composition::{decode, game::Game},
  project::with_village,
};

/// Rebuild from the trusted local snapshot and check both targets before lowering.
pub fn accepted(files: &Files, manifest: &[u8]) -> Result<Game> {
  with_village(|p| Ok(decode::checked(manifest, &p.inspect(files)?.game)?))
}

#[cfg(test)]
fn fixture() -> Files {
  Files::from([
    ("Game.legion".into(), include_str!("../../composition/examples/village/Game.legion").into()),
    ("scene.legion".into(), include_str!("../../composition/examples/village/scene.legion").into()),
    ("Game.lock".into(), include_str!("../../composition/examples/village/Game.lock").into()),
  ])
}
#[test]
fn accepted_bytes_are_not_authority() {
  use legion_authoring::composition::manifest;
  let mut files = fixture();
  let game = with_village(|p| p.inspect(&files).unwrap().game);
  let bytes = manifest::encode(&game).unwrap();
  assert_eq!(accepted(&files, &bytes).unwrap(), game);
  assert!(accepted(&files, &bytes[1..]).is_err());
  files.insert("Game.legion".into(), files["Game.legion"].replace("amount = 10", "amount = 20"));
  assert!(accepted(&files, &bytes).is_err());
}

use legion_authoring::composition::{identity::Id, locking::Package};

/// Closed set of reviewed village implementations. No name-based fallback.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Implementation {
  /// Atomic pickup and optional presentation.
  Crystal,
  /// Atomic key spend and unlock.
  Door,
  /// Expiration before conditional refresh.
  Haste,
  /// Atomic payment and repair.
  Smith,
}

impl Implementation {
  /// Resolve an exact trusted revision tuple after host review. Never authorizes execution.
  pub fn resolve(pin: &Package) -> Result<Self> {
    let id = u128::from_be_bytes(pin.id.bytes());
    let selected = match id {
      1 => Self::Crystal,
      2 => Self::Door,
      3 => Self::Haste,
      4 => Self::Smith,
      _ => return Err("unregistered implementation".into()),
    };
    if pin.revision.0.bytes() != (id + 256).to_be_bytes()
      || pin.implementation.0.bytes() != (id + 512).to_be_bytes()
      || !pin.dependencies.is_empty()
    {
      return Err("stale approval".into());
    }
    Ok(selected)
  }

  /// Exact approved semantic order inside an occurrence.
  pub fn rules(self) -> &'static [&'static str] {
    match self {
      Self::Crystal => &["collect", "sparkle"],
      Self::Door => &["unlock"],
      Self::Haste => &["expire", "drink"],
      Self::Smith => &["trade"],
    }
  }
}

/// Check implementation coverage against the built-in, independently supplied host profile.
pub fn registry(files: &Files, bytes: &[u8]) -> Result<Vec<(Id, Implementation)>> {
  let game = accepted(files, bytes)?;
  game.lock.packages().map(|p| Ok((p.id, Implementation::resolve(p)?))).collect()
}

#[test]
fn exact_registry() {
  use legion_authoring::composition::manifest;
  let files = fixture();
  let game = with_village(|p| p.inspect(&files).unwrap().game);
  let rows = registry(&files, &manifest::encode(&game).unwrap()).unwrap();
  assert_eq!(rows.len(), 4);
  for original in game.lock.packages() {
    for field in 0..4 {
      let mut pin = original.clone();
      match field {
        0 => pin.id = game.id,
        1 => pin.revision.0 = game.id,
        2 => pin.implementation.0 = game.id,
        _ => pin.dependencies.push(game.id),
      }
      assert_eq!(
        Implementation::resolve(&pin).unwrap_err().message,
        if field == 0 { "unregistered implementation" } else { "stale approval" }
      );
    }
  }
}

use legion_authoring::composition::{
  game::{Occurrence, Scalar},
  manifest,
};
use std::collections::{BTreeMap, BTreeSet};

/// A closed, numeric binding. Project labels never become Rust identifiers.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Slot {
  /// Player one and the saved gem.
  Gem,
  /// Matching player and gate, numbered 1 through 3.
  Gate(u8),
  /// Player one's boost deadline and compile-time duration.
  Boost(u32),
  /// Buyer one and smith one.
  Shop,
}

/// One selected occurrence in validated execution order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Use {
  /// Stable identity, independent of the alias.
  pub instance: Id,
  /// Shared implementation selected once per package.
  pub implementation: Implementation,
  /// Bound storage roles.
  pub slot: Slot,
}

/// Opaque specialization result. Consumers cannot alter the validated schedule.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
  game: Option<Game>,
  uses: Vec<Use>,
  amount: u32,
}

fn number(o: &Occurrence, key: &str) -> Result<u32> {
  match o.values.get(key) {
    Some(Scalar::Number(n)) => u32::try_from(*n).map_err(|_| "invalid value".into()),
    _ => Err("invalid value".into()),
  }
}

fn bind(o: &Occurrence, implementation: Implementation) -> Result<Slot> {
  let role = |name: &str| o.roles.get(name).map_or("", String::as_str);
  match implementation {
    Implementation::Crystal if role("player") == "player1" && role("crystal") == "gem1" => Ok(Slot::Gem),
    Implementation::Haste if role("player") == "player1" => Ok(Slot::Boost(number(o, "ticks")?)),
    Implementation::Smith if role("buyer") == "player1" && role("seller") == "smith1" => Ok(Slot::Shop),
    Implementation::Door => {
      for n in 1..=3 {
        if role("player") == format!("player{n}") && role("door") == format!("gate{n}") {
          return Ok(Slot::Gate(n));
        }
      }
      Err("unsupported gate binding".into())
    }
    _ => Err("unsupported village binding".into()),
  }
}

impl Plan {
  /// Empty scaffolding for subtraction measurements only; not an accepted empty LG26 game.
  pub fn baseline() -> Self {
    Self { game: None, uses: vec![], amount: 0 }
  }

  /// Build from accepted source and its exact checked requirements.
  pub fn checked(files: &Files, bytes: &[u8]) -> Result<Self> {
    let game = accepted(files, bytes)?;
    let implementations = game
      .lock
      .packages()
      .map(|p| Ok((p.id, Implementation::resolve(p)?)))
      .collect::<Result<BTreeMap<_, _>>>()?;
    let mut uses = vec![];
    let mut slots = BTreeSet::new();
    let mut amount = 0;
    let mut order = vec![];
    for o in &game.occurrences {
      let implementation = implementations[&o.package];
      let slot = bind(o, implementation)?;
      if !slots.insert(slot) {
        return Err("duplicate simulation slot".into());
      }
      if slot == Slot::Gem {
        amount = number(o, "amount")?;
      }
      for rule in implementation.rules() {
        order.push(format!("game/{}/{rule}", o.id));
      }
      uses.push(Use { instance: o.id, implementation, slot });
    }
    if game.order != order || order.len() > 8 {
      return Err("unsupported schedule".into());
    }
    Ok(Self { game: Some(game), uses, amount })
  }

  /// Derive the accepted manifest in memory without refreshing the game lock.
  pub fn build(files: &Files) -> Result<Self> {
    let game = with_village(|p| p.inspect(files))?.game;
    Self::checked(files, &manifest::encode(&game)?)
  }

  /// Selected uses, ordered by durable identity after semantic validation.
  pub fn uses(&self) -> &[Use] {
    &self.uses
  }
}

#[test]
fn static_schedule() {
  let mut files = fixture();
  let plan = Plan::build(&files).unwrap();
  assert_eq!(
    plan.uses.iter().map(|u| u.slot).collect::<Vec<_>>(),
    [Slot::Gem, Slot::Gate(1), Slot::Gate(2), Slot::Boost(500), Slot::Shop]
  );
  assert_eq!(plan.game.as_ref().unwrap().order.len(), 7);
  files.insert("scene.legion".into(), files["scene.legion"].replace("north_gate", "west"));
  assert_eq!(Plan::build(&files).unwrap(), plan);
  files.insert("scene.legion".into(), files["scene.legion"].replace("gate1", "gate3"));
  assert_eq!(Plan::build(&files).unwrap_err().message, "unsupported gate binding");
}

/// Exact u32 layout for the generated repr(C) simulation, excluding call stack and host I/O.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Layout {
  /// Ordered state fields with initial values; tick is always present.
  pub fields: Vec<(String, u32)>,
  /// Bytes of game state including the tick counter.
  pub state_bytes: usize,
  /// State, input, cursor, event count, packed events and selected content.
  pub simulation_bytes: usize,
  /// Maximum number of rules per tick, also bounding event reservations.
  pub rules: usize,
  /// Distinct selected implementations.
  pub packages: usize,
}
impl Plan {
  /// Compute storage from selected roles only. All fields have four-byte alignment.
  pub fn layout(&self) -> Layout {
    let mut fields = vec![("tick".into(), 0)];
    for item in &self.uses {
      match item.slot {
        Slot::Gem => fields.extend([
          ("health".into(), 3),
          ("maximum".into(), 10),
          ("present".into(), 1),
          ("saved".into(), 0),
        ]),
        Slot::Gate(n) => fields.extend([(format!("keys{n}"), 1), (format!("locked{n}"), 1)]),
        Slot::Boost(_) => fields.push(("until".into(), 0)),
        Slot::Shop => fields.extend([("gold".into(), 2), ("till".into(), 0), ("durability".into(), 70)]),
      }
    }
    let state_bytes = fields.len() * 4;
    Layout {
      fields,
      state_bytes,
      simulation_bytes: state_bytes + 16 + 4 * usize::from(self.amount != 0),
      rules: self.game.as_ref().map_or(0, |g| g.order.len()),
      packages: self.game.as_ref().map_or(0, |g| g.lock.packages().count()),
    }
  }
}

#[test]
fn storage_by_selected_role() {
  let empty = Plan::baseline().layout();
  assert_eq!((empty.state_bytes, empty.simulation_bytes, empty.rules), (4, 20, 0));
  let mut files = fixture();
  let full = Plan::build(&files).unwrap().layout();
  assert_eq!((full.state_bytes, full.simulation_bytes, full.packages), (52, 72, 4));
  files.get_mut("scene.legion").unwrap().push_str("\n[instance east]\nid=\"00000000000000000000000000000026\"\npackage=\"00000000000000000000000000000002\"\nrole.player=\"player3\"\nrole.door=\"gate3\"\n");
  let more = Plan::build(&files).unwrap().layout();
  assert_eq!((more.state_bytes, more.simulation_bytes, more.rules, more.packages), (60, 80, 8, 4));
}

mod artifact;
mod content;
mod emit;
pub use artifact::report;

#[test]
fn stable_codegen_under_reordering_and_rejection() {
  let mut files = fixture();
  let expected = Plan::build(&files).unwrap();
  let sections = files["scene.legion"].split("[instance ").skip(1).collect::<Vec<_>>();
  let reordered = sections.into_iter().rev().map(|section| format!("[instance {section}\n")).collect();
  files.insert("scene.legion".into(), reordered);
  let bytes = expected.replay_manifest().unwrap().unwrap();
  let mut broken = bytes.clone();
  let start = std::time::Instant::now();
  for i in 0..128 {
    broken[i] ^= 1;
    assert!(Plan::checked(&files, &broken).is_err());
    broken[i] ^= 1;
    let plan = Plan::checked(&files, &bytes).unwrap();
    assert_eq!(plan, expected);
    assert_eq!(plan.rust(), expected.rust());
  }
  let elapsed = start.elapsed();
  eprintln!("128 checked rejection/rebuild pairs: {elapsed:?}");
  assert!(elapsed < std::time::Duration::from_secs(5));
}
