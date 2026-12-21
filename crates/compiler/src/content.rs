// SPDX-License-Identifier: MIT OR Apache-2.0
//! Content compatibility requires both current host approvals, not just equal code.
use super::{Plan, Slot};
use legion_authoring::{
  Result,
  composition::{catalog::Target, game::Scalar, manifest, targets::Change},
  project::with_village,
};

impl Plan {
  /// Initial crystal slot, or zero if there is no crystal.
  pub fn amount(&self) -> u32 {
    self.amount
  }

  /// Canonical authoritative replay input. Measurement scaffolding has no game identity.
  pub fn replay_manifest(&self) -> Result<Option<Vec<u8>>> {
    Ok(self.game.as_ref().map(manifest::encode).transpose()?)
  }

  /// Revalidate both games on both hosts. Source equality by itself never permits reuse.
  pub fn compare(&self, next: &Self) -> Result<Change> {
    let (Some(old), Some(new)) = (&self.game, &next.game) else {
      return Err("missing replay identity".into());
    };
    with_village(|p| {
      let native = p.host(Target::Native).classify(old, new)?;
      let wasm = p.host(Target::Wasm).classify(old, new)?;
      if native != wasm || native == Change::Recompile || self.rust() != next.rust() {
        return Ok(Change::Recompile);
      }
      Ok(native)
    })
  }

  /// Hypothetical content comparison only. Never changes the accepted plan or files.
  pub fn compare_amount(&self, amount: u32) -> Result<Change> {
    if !(1..=100).contains(&amount) {
      return Err("invalid value".into());
    }
    let mut game = self.game.clone().ok_or("missing replay identity")?;
    let index = self.uses.iter().position(|u| u.slot == Slot::Gem).ok_or("no crystal slot")?;
    game.occurrences[index].values.insert("amount".into(), Scalar::Number(amount.into()));
    self.compare(&Self { game: Some(game), uses: self.uses.clone(), amount })
  }
}

#[test]
fn content_changes_repin_without_relinking() {
  let mut files = super::fixture();
  let plan = Plan::build(&files).unwrap();
  assert_eq!(plan.compare_amount(10).unwrap(), Change::Unchanged);
  for n in [0, 101, u32::MAX] {
    assert_eq!(plan.compare_amount(n).unwrap_err().code, "parameter.invalid");
  }
  for n in [1, 20, 100] {
    assert_eq!(plan.compare_amount(n).unwrap(), Change::Content);
  }
  files.insert("Game.legion".into(), files["Game.legion"].replace("amount = 10", "amount = 20"));
  let next = Plan::build(&files).unwrap();
  assert_eq!(plan.compare(&next).unwrap(), Change::Content);
  assert_eq!(plan.rust(), next.rust());
  assert_ne!(plan.replay_manifest().unwrap(), next.replay_manifest().unwrap());
  files.insert("scene.legion".into(), files["scene.legion"].replace("ticks = 500", "ticks = 400"));
  let structural = Plan::build(&files).unwrap();
  assert_eq!(plan.compare(&structural).unwrap(), Change::Recompile);
  assert_ne!(plan.rust(), structural.rust());
  assert!(plan.compare(&Plan::baseline()).is_err());
}
