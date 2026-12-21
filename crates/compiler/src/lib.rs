// SPDX-License-Identifier: MIT OR Apache-2.0
//! Offline village specialization. No plugin loading or execution of project text.
#![forbid(unsafe_code)]
use legion_authoring::{Files, Result, composition::{decode, game::Game}, project::with_village};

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
      assert_eq!(Implementation::resolve(&pin).unwrap_err().message,
        if field == 0 { "unregistered implementation" } else { "stale approval" });
    }
  }
}
