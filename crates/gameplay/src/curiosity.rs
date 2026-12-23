// SPDX-License-Identifier: MIT OR Apache-2.0
//! Something Worth Seeing: trusted, single-owner extension of the river example.
//! Bryan Maynard chose testimony without borrowed preferences. Original AI-assisted
//! implementation; see RIVER.md for input ordering, freshness and RIV2.
use super::{Frame, Interest, REEDS, RestoreError, River, TurnError, View, WILLOW, WorldId};
use crate::events::Mail;
use core::task::Poll;

const FRESH: u64 = 24;

/// One claim of light, not evidence of the river's actual conditions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Account {
  /// Nonzero speaker local to this fixture.
  pub speaker: u8,
  /// Claimed landing, 1 through 3.
  pub place: u8,
  /// When the speaker claims to have seen it, not when Mira heard it.
  pub observed: u64,
}
impl Account {
  fn valid(self, now: u64, due: u64) -> bool {
    self.speaker != 0
      && (WILLOW..=REEDS).contains(&self.place)
      && self.observed != 0
      && self.observed <= now
      && due > self.observed
      && due - self.observed < FRESH
      && now - self.observed < FRESH
  }
}

/// Rejection leaves the tick, input and existing slot untouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferError {
  /// Finish pending work or correct the tick before offering.
  Turn(TurnError),
  /// Invalid identity, place, chronology or age.
  Invalid,
  /// Evidence no newer than the retired observation watermark.
  Replay,
  /// Retry without a report, or wait for the slot to clear.
  Occupied,
}

#[derive(Clone, Copy)]
enum Slot {
  Empty(u64),
  Transit(Mail<Account>),
  Heard(Account, u64),
  Wondering(Account, u64),
}
impl Interest for Slot {
  fn begin(&mut self, tick: u64) {
    if let Self::Heard(a, due) | Self::Wondering(a, due) = *self {
      *self =
        if tick - a.observed >= FRESH { Self::Empty(a.observed) } else { Self::Wondering(a, due) };
    }
  }
  fn notice(&mut self, place: u8, light: bool, clear: bool) {
    if let Self::Wondering(a, _) = *self
      && place == a.place
      && (light || clear)
    {
      *self = Self::Empty(a.observed);
    }
  }
  #[inline(never)]
  fn deliver(&mut self, tick: u64, frame: Frame) {
    if let Self::Transit(mail) = self
      && let Some(a) = mail.deliver(tick)
    {
      *self = if frame.exchange_accepted && frame.speaking {
        Self::Heard(a, tick)
      } else {
        Self::Empty(a.observed)
      };
    }
  }
  fn question(&self) -> Option<u8> {
    if let Self::Wondering(a, _) = self { Some(a.place) } else { None }
  }
}

/// One optional question, never a second simulation. `A` selects learned attachment.
/// Use from one trusted caller, as in the river probes. No I/O, callbacks or heap.
pub struct Curious<const A: bool> {
  river: River<A>,
  slot: Slot,
}
impl<const A: bool> Curious<A> {
  /// Start a fresh world without testimony.
  pub fn new(world: WorldId) -> Self {
    Self { river: River::new(world), slot: Slot::Empty(0) }
  }
  /// Copy a frame with no new claim. Pending delivery still uses this frame's hearing conditions.
  pub fn submit(&mut self, tick: u64, frame: Frame) -> Result<(), TurnError> {
    self.river.submit(tick, frame)
  }
  /// Reserve speech at a future tick and submit its sending frame as one acceptance.
  /// On error retry the same tick with corrected input. The caller retains both copies.
  pub fn offer(
    &mut self,
    tick: u64,
    frame: Frame,
    account: Account,
    due: u64,
  ) -> Result<(), OfferError> {
    self.river.turn.check(tick).map_err(OfferError::Turn)?;
    if due <= tick || !account.valid(tick, due) {
      return Err(OfferError::Invalid);
    }
    let Slot::Empty(last) = self.slot else { return Err(OfferError::Occupied) };
    if account.observed <= last {
      return Err(OfferError::Replay);
    }
    let mut mail = Mail::default();
    mail.send(tick, due, account).map_err(|_| OfferError::Invalid)?;
    self.submit(tick, frame).map_err(OfferError::Turn)?;
    self.slot = Slot::Transit(mail);
    Ok(())
  }
  /// Spend up to four phases. Retry zero allowance with a positive budget; resume pending work only.
  pub fn resume(&mut self, allowance: u32) -> Result<Poll<u64>, TurnError> {
    self.river.advance(allowance, &mut self.slot)
  }
  /// Completed authorized projection, without private questions.
  pub fn view(&self) -> Result<View, TurnError> {
    self.river.view()
  }
  /// Trusted completed river events, not a speech or memory channel.
  pub fn events(&self) -> Result<&[u8], TurnError> {
    self.river.events()
  }
  /// Copy the completed RIV2 record. Reading transit must not acknowledge live mail.
  pub fn save(&self) -> Result<[u8; 104], TurnError> {
    let mut out = [0; 104];
    out[..80].copy_from_slice(&self.river.save()?);
    out[..4].copy_from_slice(b"RIV2");
    let (stage, a, due) = match self.slot {
      Slot::Empty(last) => {
        out[88..96].copy_from_slice(&last.to_le_bytes());
        return Ok(out);
      }
      Slot::Transit(mut copy) => {
        let due = copy.due().ok_or(TurnError::Faulted)?;
        (1, copy.deliver(due).ok_or(TurnError::Faulted)?, due)
      }
      Slot::Heard(a, d) => (2, a, d),
      Slot::Wondering(a, d) => (3, a, d),
    };
    out[80..83].copy_from_slice(&[stage, a.speaker, a.place]);
    out[88..96].copy_from_slice(&a.observed.to_le_bytes());
    out[96..].copy_from_slice(&due.to_le_bytes());
    Ok(out)
  }
  /// Validate both pieces in scratch storage before replacing live state. Reject RIV1;
  /// on busy finish the turn first. Success clears prior events without replaying delivery.
  pub fn restore(&mut self, raw: &[u8]) -> Result<(), RestoreError> {
    use RestoreError::*;
    self.river.turn.completed().map_err(Turn)?;
    let b: &[u8; 104] = raw.try_into().map_err(|_| Length)?;
    if &b[..4] != b"RIV2" {
      return Err(Incompatible);
    }
    let mut base = [0; 80];
    base.copy_from_slice(&b[..80]);
    base[..4].copy_from_slice(b"RIV1");
    let mut river = River::new(self.river.world);
    river.restore(&base)?;
    let now = river.turn.completed().map_err(Turn)?;
    let observed = u64::from_le_bytes(b[88..96].try_into().map_err(|_| Length)?);
    let due = u64::from_le_bytes(b[96..].try_into().map_err(|_| Length)?);
    let a = Account { speaker: b[81], place: b[82], observed };
    if b[83..88] != [0; 5] || (b[80] != 0 && !a.valid(now, due)) {
      return Err(Invalid);
    }
    let slot = match b[80] {
      0 if b[81..83] == [0; 2] && due == 0 && (observed == 0 || observed < now) => {
        Slot::Empty(observed)
      }
      1 if due > now => {
        let mut mail = Mail::default();
        mail.send(now, due, a).map_err(|_| Invalid)?;
        Slot::Transit(mail)
      }
      2 if due == now => Slot::Heard(a, due),
      3 if due < now => Slot::Wondering(a, due),
      _ => return Err(Invalid),
    };
    *self = Self { river, slot };
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::geography::{Conditions, REACH};
  const CLAIM: Account = Account { speaker: 7, place: REACH, observed: 1 };
  fn dusk() -> Frame {
    Frame {
      evening: true,
      rested: true,
      clear: true,
      water: Conditions { safe: true, visible: true, ..Conditions::default() },
      ..Frame::default()
    }
  }
  fn listen() -> Frame {
    Frame { speaking: true, exchange_accepted: true, ..Frame::default() }
  }
  fn step(c: &mut Curious<true>, f: Frame) {
    let tick = c.view().unwrap().tick + 1;
    c.submit(tick, f).unwrap();
    assert_eq!(c.resume(4), Ok(Poll::Ready(tick)));
  }
  fn heard() -> Curious<true> {
    let mut c = Curious::new(WorldId::MIN);
    c.offer(1, Frame::default(), CLAIM, 2).unwrap();
    assert_eq!(c.resume(4), Ok(Poll::Ready(1)));
    step(&mut c, listen());
    c
  }
  #[test]
  fn delayed_speech_is_not_a_secondhand_sunset() {
    for due in [2, 9, 23] {
      for audible in [false, true] {
        let mut c = Curious::<true>::new(WorldId::MIN);
        c.offer(1, Frame::default(), CLAIM, due).unwrap();
        assert_eq!(c.resume(0), Err(TurnError::ZeroBudget));
        assert_eq!(c.resume(1), Ok(Poll::Pending));
        assert_eq!(c.offer(1, listen(), CLAIM, due), Err(OfferError::Turn(TurnError::Busy)));
        assert_eq!(c.view(), Err(TurnError::Busy));
        assert_eq!(c.save(), Err(TurnError::Busy));
        assert_eq!(c.restore(&[]), Err(RestoreError::Turn(TurnError::Busy)));
        assert_eq!(c.resume(4), Ok(Poll::Ready(1)));
        for tick in 2..=due {
          let save = c.save().unwrap();
          assert_eq!(save[80], 1);
          assert_eq!(c.save().unwrap(), save);
          c.restore(&save).unwrap();
          step(&mut c, Frame { speaking: tick != due || audible, ..listen() });
        }
        let save = c.save().unwrap();
        assert_eq!(save[33..75], [0; 42]);
        assert_eq!(save[80], if audible { 2 } else { 0 });
        c.restore(&save).unwrap();
        step(&mut c, dusk());
        assert_eq!(c.save().unwrap()[30], if audible { REACH } else { WILLOW });
        assert_eq!(c.save().unwrap()[33..75], [0; 42]);
      }
    }
  }
  #[test]
  fn only_personal_evidence_at_the_right_place_answers() {
    for (clear, visible, lit, busy, shifted, answered) in [
      (true, true, false, false, false, true),
      (false, true, true, false, false, true),
      (false, true, false, false, false, false),
      (true, false, true, false, false, false),
      (true, true, true, true, false, false),
      (true, true, true, false, true, false),
    ] {
      let mut c = heard();
      let mut f = dusk();
      f.clear = clear;
      f.water.visible = visible;
      f.water.lit = if lit { 1 << REACH } else { 0 };
      f.water.changed = shifted;
      f.exchange_accepted = busy;
      f.speaking = busy;
      for _ in 0..4 {
        step(&mut c, f);
      }
      assert_eq!(c.save().unwrap()[80], 3);
      step(&mut c, f);
      let end = c.save().unwrap();
      assert_eq!(end[80], if answered { 0 } else { 3 });
      assert_eq!(end[37], if lit && answered { 2 } else { 0 });
      if !answered {
        step(&mut c, Frame::default());
        step(&mut c, dusk());
        assert_eq!(c.save().unwrap()[30], REACH);
      }
    }
  }
  #[test]
  fn curiosity_never_overrides_preference_closure_fatigue_or_duty() {
    let mut c = Curious::<true>::new(WorldId::MIN);
    let mut f = dusk();
    f.water.lit = 1 << WILLOW;
    for _ in 0..5 {
      step(&mut c, f);
    }
    c.offer(6, Frame::default(), CLAIM, 7).unwrap();
    assert_eq!(c.resume(4), Ok(Poll::Ready(6)));
    step(&mut c, listen());
    step(&mut c, Frame { clear: false, ..dusk() });
    assert_eq!(c.save().unwrap()[30], WILLOW);
    for (frame, target) in [
      (Frame { closed: 1 << REACH, ..dusk() }, WILLOW),
      (Frame { rested: false, ..dusk() }, 0),
      (Frame { obligation: true, ..dusk() }, 0),
    ] {
      let mut c = heard();
      step(&mut c, frame);
      assert_eq!(c.save().unwrap()[30], target);
      assert_eq!(c.save().unwrap()[80], 3);
    }
    let mut c = heard();
    let mut unsafe_water = dusk();
    unsafe_water.water.safe = false;
    step(&mut c, unsafe_water);
    assert_eq!(c.save().unwrap()[31], 2);
    step(&mut c, dusk());
    step(&mut c, Frame { emergency: true, informed: true, ..dusk() });
    assert_eq!(c.events().unwrap(), &[7]);
    assert_eq!(c.save().unwrap()[80], 3);
    step(&mut c, Frame::default());
    step(&mut c, dusk());
    assert_eq!(c.save().unwrap()[30], REACH);
  }
  #[test]
  fn stale_questions_do_not_cancel_commitments_or_accept_replays() {
    let mut c = heard();
    let before = c.save().unwrap();
    assert_eq!(c.offer(3, dusk(), CLAIM, 4), Err(OfferError::Occupied));
    assert_eq!(c.save().unwrap(), before);
    for _ in 3..24 {
      step(&mut c, Frame::default());
    }
    step(&mut c, dusk());
    assert_eq!(c.save().unwrap()[30], REACH);
    step(&mut c, dusk());
    assert_eq!(c.events().unwrap(), &[2]);
    assert_eq!(c.save().unwrap()[80], 0);
    let mut c = heard();
    for _ in 0..5 {
      step(&mut c, dusk());
    }
    let save = c.save().unwrap();
    c.restore(&save).unwrap();
    assert_eq!(c.offer(8, dusk(), CLAIM, 9), Err(OfferError::Replay));
    c.offer(8, dusk(), Account { observed: 8, ..CLAIM }, 9).unwrap();
  }
  #[test]
  fn viewers_and_restores_never_supply_or_repeat_testimony() {
    let mut sealed = Curious::<true>::new(WorldId::MIN);
    let mut watched = Curious::<true>::new(WorldId::MIN);
    for (i, f) in
      [Frame::default(), listen(), dusk(), dusk(), dusk(), dusk(), dusk()].into_iter().enumerate()
    {
      let tick = i as u64 + 1;
      for c in [&mut sealed, &mut watched] {
        if i == 0 {
          c.offer(tick, f, CLAIM, 2).unwrap();
        } else {
          c.submit(tick, f).unwrap();
        }
      }
      assert_eq!(sealed.resume(4), Ok(Poll::Ready(tick)));
      while watched.resume(1).unwrap().is_pending() {
        assert_eq!(watched.events(), Err(TurnError::Busy));
        assert_eq!(watched.view(), Err(TurnError::Busy));
      }
      for _ in 0..5 {
        watched.view().unwrap();
      }
      assert_eq!(sealed.events(), watched.events());
      let saved = watched.save().unwrap();
      assert_eq!(saved, sealed.save().unwrap());
      watched.restore(&saved).unwrap();
      assert!(watched.events().unwrap().is_empty());
    }
  }

  #[test]
  fn repeated_hearing_expires_without_refresh_or_starvation() {
    let mut c = Curious::<true>::new(WorldId::MIN);
    for cycle in 0..1000 {
      let start = 1 + cycle * 25;
      let a = Account { observed: start, ..CLAIM };
      c.offer(start, Frame::default(), a, start + 2).unwrap();
      assert_eq!(c.resume(4), Ok(Poll::Ready(start)));
      step(&mut c, Frame::default());
      step(&mut c, listen());
      for age in 3..24 {
        assert_eq!(
          c.offer(start + age, listen(), a, start + age + 1),
          Err(if age == 23 { OfferError::Invalid } else { OfferError::Occupied })
        );
        step(&mut c, Frame::default());
        assert_eq!(c.save().unwrap()[80], 3);
      }
      step(&mut c, Frame::default());
      let expired = c.save().unwrap();
      assert_eq!(expired[80..88], [0; 8]);
      c.restore(&expired).unwrap();
    }
  }

  #[test]
  fn invalid_claims_and_corrupt_saves_are_atomic() {
    let mut c = heard();
    step(&mut c, dusk());
    let good = c.save().unwrap();
    for (a, due) in [
      (Account { observed: 5, ..CLAIM }, 6),
      (Account { observed: 0, ..CLAIM }, 5),
      (Account { speaker: 0, ..CLAIM }, 5),
      (Account { place: 4, ..CLAIM }, 5),
      (CLAIM, 4),
      (CLAIM, 25),
    ] {
      assert_eq!(c.offer(4, dusk(), a, due), Err(OfferError::Invalid));
    }
    for (i, v) in [
      (80, 0),
      (80, 1),
      (80, 2),
      (80, 4),
      (81, 0),
      (82, 4),
      (83, 1),
      (87, 1),
      (88, 0),
      (88, 4),
      (96, 1),
      (96, 25),
      (75, 1),
    ] {
      let mut bad = good;
      bad[i] = v;
      assert_eq!(c.restore(&bad), Err(RestoreError::Invalid));
      assert_eq!(c.save().unwrap(), good);
      assert_eq!(c.events().unwrap(), &[1]);
    }
    let mut old = River::<true>::new(WorldId::MIN);
    assert_eq!(old.restore(&good), Err(RestoreError::Length));
    assert_eq!(c.restore(&old.save().unwrap()), Err(RestoreError::Length));
    assert_eq!(Curious::<false>::new(WorldId::MIN).restore(&good), Err(RestoreError::Incompatible));
    assert_eq!(
      Curious::<true>::new(WorldId::new(2).unwrap()).restore(&good),
      Err(RestoreError::World)
    );
    let mut last = Curious::<true>::new(WorldId::MIN).save().unwrap();
    last[21..29].copy_from_slice(&(u64::MAX - 2).to_le_bytes());
    c.restore(&last).unwrap();
    c.offer(u64::MAX - 1, dusk(), Account { observed: u64::MAX - 1, ..CLAIM }, u64::MAX).unwrap();
    assert_eq!(c.resume(4), Ok(Poll::Ready(u64::MAX - 1)));
    step(&mut c, listen());
    assert_eq!(c.submit(0, dusk()), Err(TurnError::TimeExhausted));
  }
}
