// SPDX-License-Identifier: MIT OR Apache-2.0
//! F29/1. Decode a complete candidate before touching the current session.
//! Structural checks do not authenticate a save or authorize its use.
use crate::{
  capacity::{Capacity, Resource},
  identity::WorldId,
  knowledge::{COLLAPSE, DELIVERY, Condition, Knowledge},
};

/// Canonical extent including three reserved bytes.
pub const BYTES: usize = 64;
/// Validation order follows WORLD.md §10.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
  /// Not exactly 64 bytes.
  Length,
  /// Not a Ferry record.
  Magic,
  /// Wrong schema, rules or report profile.
  Incompatible,
  /// Not the registered namespace.
  WrongWorld,
  /// Non-boolean or nonzero reserved bytes.
  Encoding,
  /// Impossible history for the closed schedule.
  InvalidState,
  /// No independent staging slot.
  Capacity(Capacity),
}
/// Trusted, completed logical values; not an observation or host credential.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot<const REPORT: bool> {
  pub(crate) world: WorldId,
  pub(crate) tick: u64,
  pub(crate) crossing: Condition,
  pub(crate) knowledge: Knowledge,
  pub(crate) help: bool,
}
impl<const REPORT: bool> Snapshot<REPORT> {
  /// Initial state, four fixed serials in the supplied registered world.
  pub fn initial(world: WorldId) -> Self {
    Self { world, tick: 0, crossing: Condition::Open, knowledge: Knowledge::default(), help: false }
  }
  /// Boundary at which execution may resume, without replaying prior output.
  pub fn tick(&self) -> u64 {
    self.tick
  }
  /// Encode into the first 64 bytes only. No writes on rejection.
  pub fn save(&self, dst: &mut [u8]) -> Result<(), Capacity> {
    Resource::Destination.check(BYTES, dst.len())?;
    dst[..8].copy_from_slice(b"FERY\x01\0\x01\0");
    dst[8..24].copy_from_slice(&self.world.get().to_be_bytes());
    dst[24..32].copy_from_slice(&self.tick.to_le_bytes());
    dst[32..40].copy_from_slice(&4u64.to_le_bytes());
    dst[40..48].copy_from_slice(&self.knowledge.report.due().unwrap_or(0).to_le_bytes());
    dst[48..56].copy_from_slice(&self.knowledge.operator.learned.to_le_bytes());
    dst[56..64].copy_from_slice(&[
      REPORT as u8,
      self.crossing as u8,
      self.knowledge.witness.condition as u8,
      self.knowledge.operator.condition as u8,
      self.help as u8,
      0,
      0,
      0,
    ]);
    Ok(())
  }
  /// Validate the whole unaligned input before replacement. `staging` counts
  /// available candidates, not bytes. All host grants remain outside the save.
  pub fn decode(world: WorldId, src: &[u8], staging: usize) -> Result<Self, Error> {
    if src.len() != BYTES {
      return Err(Error::Length);
    }
    if &src[..4] != b"FERY" {
      return Err(Error::Magic);
    }
    if src[4..8] != [1, 0, 1, 0] {
      return Err(Error::Incompatible);
    }
    if src[8..24] != world.get().to_be_bytes() {
      return Err(Error::WrongWorld);
    }
    if src[56..61].iter().any(|&v| v > 1) || src[61..] != [0; 3] {
      return Err(Error::Encoding);
    }
    if src[56] != REPORT as u8 {
      return Err(Error::Incompatible);
    }
    let word = |i: usize| u64::from_le_bytes(src[i..i + 8].try_into().unwrap());
    let tick = word(24);
    let transit = REPORT && (COLLAPSE..DELIVERY).contains(&tick);
    let warned = REPORT && tick >= DELIVERY;
    let learned = word(48);
    if word(32) != 4
      || word(40) != if transit { DELIVERY } else { 0 }
      || learned != if warned { DELIVERY } else { 0 }
      || (tick <= COLLAPSE && src[57] != (tick == COLLAPSE) as u8)
      || src[58] != (tick >= COLLAPSE) as u8
      || src[59] != warned as u8
      || (src[60] == 1 && !(warned && tick > learned))
    {
      return Err(Error::InvalidState);
    }
    Resource::Staging.check(1, staging).map_err(Error::Capacity)?;
    let mut state = Self::initial(world);
    state.tick = tick;
    if src[57] == 1 {
      state.crossing = Condition::Impassable;
    }
    if tick >= COLLAPSE {
      state.knowledge.witness_collapse();
    }
    // Restore evidence, not the host-visible events which originally caused it.
    if REPORT && tick >= COLLAPSE {
      if !state.knowledge.send_warning() {
        return Err(Error::InvalidState);
      }
      if warned && !state.knowledge.receive(learned) {
        return Err(Error::InvalidState);
      }
    }
    state.help = src[60] == 1;
    Ok(state)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  const GOLDEN: [u8; 64] = [
    70, 69, 82, 89, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 11, 0, 0, 0, 0, 0, 0, 0, 4,
    0, 0, 0, 0, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0, 0, 0,
  ];
  #[test]
  fn warning_in_transit() {
    let read = |s: &[u8]| Snapshot::<true>::decode(WorldId::MIN, s, 1);
    let snapshot = read(&GOLDEN).unwrap();
    let mut out = [99; 65];
    for n in 0..64 {
      assert_eq!(read(&GOLDEN[..n]), Err(Error::Length));
      assert_eq!(
        snapshot.save(&mut out[..n]),
        Err(Capacity { resource: Resource::Destination, required: 64, supplied: n })
      );
      assert_eq!(out, [99; 65]);
    }
    snapshot.save(&mut out[1..]).unwrap();
    assert_eq!(out[0], 99);
    assert_eq!(out[1..], GOLDEN);
    assert_eq!(read(&out), Err(Error::Length));
    assert_eq!(read(&out[1..]), Ok(snapshot));
    for (i, v, error) in [
      (0, 0, Error::Magic),
      (4, 2, Error::Incompatible),
      (6, 2, Error::Incompatible),
      (8, 1, Error::WrongWorld),
      (32, 5, Error::InvalidState),
      (40, 0, Error::InvalidState),
      (48, 12, Error::InvalidState),
      (56, 0, Error::Incompatible),
      (58, 0, Error::InvalidState),
      (59, 1, Error::InvalidState),
      (60, 1, Error::InvalidState),
    ] {
      let mut bad = GOLDEN;
      bad[i] = v;
      assert_eq!(Snapshot::<true>::decode(WorldId::MIN, &bad, 0), Err(error));
    }
    for i in 56..64 {
      let mut bad = GOLDEN;
      bad[i] = 2;
      assert_eq!(read(&bad), Err(Error::Encoding));
    }
    assert_eq!(
      Snapshot::<true>::decode(WorldId::MIN, &GOLDEN, 0),
      Err(Error::Capacity(Capacity { resource: Resource::Staging, required: 1, supplied: 0 }))
    );
  }
  #[test]
  fn all_boolean_combinations_at_each_boundary() {
    for t in 0..=14 {
      for bits in 0..32 {
        let mut bytes = GOLDEN;
        bytes[24] = t;
        for i in 0..5 {
          bytes[56 + i] = (bits >> i) & 1;
        }
        let reports = bits & 1 == 1;
        let warned = reports && t >= 12;
        bytes[40] = if reports && (10..12).contains(&t) { 12 } else { 0 };
        bytes[48] = if warned { 12 } else { 0 };
        let valid = (t > 10 || (bits & 2 != 0) == (t == 10))
          && (bits & 4 != 0) == (t >= 10)
          && (bits & 8 != 0) == warned
          && (bits & 16 == 0 || (warned && t >= 13));
        let run = if reports {
          Snapshot::<true>::decode(WorldId::MIN, &bytes, 1).is_ok()
        } else {
          Snapshot::<false>::decode(WorldId::MIN, &bytes, 1).is_ok()
        };
        assert_eq!(run, valid, "tick {t} bits {bits}");
      }
    }
  }
}
