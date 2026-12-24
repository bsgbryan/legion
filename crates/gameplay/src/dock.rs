// SPDX-License-Identifier: MIT OR Apache-2.0
//! The Empty Place on the Dock. Original AI-assisted extension of Bryan Maynard's
//! river fixture. Trusted single-owner research API, not a camera or save SDK.
use super::{
  Frame, RestoreError, TurnError, View, WorldId,
  curiosity::{Account, Curious, OfferError},
};
use crate::identity::{Object, Objects};
use core::task::Poll;

/// Inclusive service boundaries; cancellation loses negative coverage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
  /// First sample of a new service.
  Start,
  /// Intermediate sample.
  During,
  /// Last sample, including any late arrival.
  End,
  /// End without a usable final sample.
  Cancel,
}
/// Evidence from one completed service, not ground truth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Outcome {
  /// At least one firsthand encounter.
  Observed = 1,
  /// Known person unseen throughout uninterrupted coverage.
  Absent = 2,
  /// No tracked person or incomplete coverage.
  Unknown = 3,
}
/// Input rejection leaves ownership and the next tick with the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
  /// Finish pending work or correct the tick.
  Turn(TurnError),
  /// Invalid service transition or arrival on cancellation.
  Sequence,
  /// Foreign, retired or unissued arrival.
  Identity,
  /// Invalid testimony outside service.
  Report(OfferError),
}
const OPEN: u8 = 1;
const GAP: u8 = 2;
const SEEN: u8 = 4;
const EXPECT: u8 = 2;
const CAP: u8 = 3;
#[derive(Default, Clone, Copy)]
struct Memory {
  serial: u64,
  last: u64,
  question: u64,
  support: u8,
  flags: u8,
  result: Option<Outcome>,
}
struct Sample {
  service: Service,
  covered: bool,
  serial: u64,
}
impl Memory {
  #[inline(never)]
  fn conclude_service(&mut self, sample: Sample, tick: u64) {
    self.result = None;
    self.flags |= OPEN;
    if !sample.covered {
      self.flags |= GAP;
    } else if sample.serial != 0 {
      if self.serial != sample.serial && self.support == 0 && self.flags & SEEN == 0 {
        self.serial = sample.serial;
        self.question = 0;
      }
      if self.serial == sample.serial {
        self.flags |= SEEN;
        self.last = tick;
      }
    }
    if matches!(sample.service, Service::End | Service::Cancel) {
      self.result = Some(if self.flags & SEEN != 0 {
        self.support = (self.support + 1).min(CAP);
        Outcome::Observed
      } else if self.flags & GAP != 0 || self.serial == 0 {
        Outcome::Unknown
      } else {
        if self.support >= EXPECT && self.question == 0 {
          self.question = tick;
        }
        self.support = self.support.saturating_sub(1);
        Outcome::Absent
      });
      self.flags = 0;
    }
  }
  fn valid(self, now: u64) -> bool {
    let seen = self.flags & SEEN != 0;
    let known = self.serial != 0;
    if self.flags > 7
      || (self.flags != 0 && (self.flags & OPEN == 0 || self.result.is_some() || now == 0))
      || self.support > CAP
      || (now - u64::from(self.flags != 0)) / 2 < u64::from(self.support)
      || (self.support > 0 && self.last < 2 * u64::from(self.support) - 1)
      || (self.question != 0 && self.last < self.question && self.question - self.last < 2)
      || self.last > now
      || self.question > now
      || known != (self.last != 0)
      || (!known && (seen || self.support != 0 || self.question != 0))
      || (self.question != 0 && (self.question < 6 || self.question == self.last))
      || (self.result.is_some() && now < 2)
    {
      return false;
    }
    match self.result {
      Some(Outcome::Observed) => self.support > 0 && self.question < self.last,
      Some(Outcome::Absent) => {
        known
          && self.last <= now - 2
          && self.support < CAP
          && (self.support == 0 || self.question != 0)
      }
      Some(Outcome::Unknown) => !known || (self.last <= now - 2 && self.question <= now - 2),
      None => {
        if self.flags == 0 {
          !known
        } else {
          self.question < now && (!known || seen || self.last < now)
        }
      }
    }
  }
}
/// As in the dock example, retain one routine alongside independent RIV2 testimony.
pub struct Regular<const A: bool> {
  inner: Curious<A>,
  world: WorldId,
  memory: Memory,
  pending: Option<Sample>,
}
impl<const A: bool> Regular<A> {
  /// Begin without familiarity. The caller owns a continuing world identity issuer.
  pub fn new(world: WorldId) -> Self {
    Self { inner: Curious::new(world), world, memory: Memory::default(), pending: None }
  }
  fn check(&self, tick: u64, opening: bool) -> Result<(), Error> {
    let now = self.view().map_err(Error::Turn)?.tick;
    if now.checked_add(1).ok_or(Error::Turn(TurnError::TimeExhausted))? != tick {
      return Err(Error::Turn(TurnError::WrongTick));
    }
    if opening != (self.memory.flags == 0) {
      return Err(Error::Sequence);
    }
    Ok(())
  }
  /// Submit an ordinary frame outside service. During service use `sample` instead.
  pub fn submit(&mut self, tick: u64, frame: Frame) -> Result<(), Error> {
    self.check(tick, true)?;
    self.inner.submit(tick, frame).map_err(Error::Turn)
  }
  /// Send a claim outside service. Delivery may overlap a later watch.
  pub fn offer(
    &mut self,
    tick: u64,
    frame: Frame,
    account: Account,
    due: u64,
  ) -> Result<(), Error> {
    self.check(tick, true)?;
    self.inner.offer(tick, frame, account, due).map_err(Error::Report)
  }
  /// Copy one sample, checking the live arrival before masking it. Reject excess
  /// arrivals upstream. The issuer is borrowed only here, never across a yield.
  pub fn sample<const N: usize>(
    &mut self,
    tick: u64,
    frame: Frame,
    service: Service,
    on_watch: bool,
    arrival: Option<Object>,
    issuer: &Objects<N>,
  ) -> Result<(), Error> {
    self.check(tick, service == Service::Start)?;
    if service == Service::Cancel && arrival.is_some() {
      return Err(Error::Sequence);
    }
    if let Some(id) = arrival
      && (id.world != self.world || issuer.lookup(id).is_err())
    {
      return Err(Error::Identity);
    }
    let covered = service != Service::Cancel
      && on_watch
      && self.view().map_err(Error::Turn)?.position == 0
      && frame.water.visible
      && !(frame.exchange_accepted && frame.speaking);
    self.inner.submit(tick, frame).map_err(Error::Turn)?;
    self.pending =
      Some(Sample { service, covered, serial: arrival.map_or(0, |id| id.serial.get()) });
    Ok(())
  }
  /// Resume only after acceptance. Retry zero allowance; commit evidence once
  /// with the completed decision, using the copied pre-motion observation.
  pub fn resume(&mut self, allowance: u32) -> Result<Poll<u64>, TurnError> {
    let done = self.inner.resume(allowance)?;
    if let Poll::Ready(tick) = done
      && let Some(s) = self.pending.take()
    {
      self.memory.conclude_service(s, tick);
    }
    Ok(done)
  }
  /// Completed public projection only, subject to host authorization.
  pub fn view(&self) -> Result<View, TurnError> {
    self.inner.view()
  }
  /// Completed river trace, excluding private knowledge.
  pub fn events(&self) -> Result<&[u8], TurnError> {
    self.inner.events()
  }
  /// Trusted diagnostic: last result until next start, support and first
  /// unanswered closing tick (zero if none). Pending reads fail.
  pub fn evidence(&self) -> Result<(Option<Outcome>, u8, u64), TurnError> {
    self.view()?;
    Ok((self.memory.result, self.memory.support, self.memory.question))
  }
  /// Copy a completed experimental RIV3 record, including open coverage.
  pub fn save(&self) -> Result<[u8; 136], TurnError> {
    let mut out = [0; 136];
    out[..104].copy_from_slice(&self.inner.save()?);
    out[..4].copy_from_slice(b"RIV3");
    let m = self.memory;
    for (dst, n) in
      out[104..128].as_chunks_mut::<8>().0.iter_mut().zip([m.serial, m.last, m.question])
    {
      dst.copy_from_slice(&n.to_le_bytes());
    }
    out[128..131].copy_from_slice(&[m.support, m.flags, m.result.map_or(0, |r| r as u8)]);
    Ok(out)
  }
  /// Restore trusted history only with its continuing issuer. Does not mint,
  /// revive or resolve historical identities. Any rejection preserves live events.
  pub fn restore(&mut self, raw: &[u8]) -> Result<(), RestoreError> {
    use RestoreError::*;
    self.view().map_err(Turn)?;
    let b: &[u8; 136] = raw.try_into().map_err(|_| Length)?;
    if &b[..4] != b"RIV3" {
      return Err(Incompatible);
    }
    let mut base = [0; 104];
    base.copy_from_slice(&b[..104]);
    base[..4].copy_from_slice(b"RIV2");
    let mut next = Self::new(self.world);
    next.inner.restore(&base)?;
    let word = |i: usize| b[i..i + 8].try_into().map(u64::from_le_bytes).map_err(|_| Length);
    next.memory = Memory {
      serial: word(104)?,
      last: word(112)?,
      question: word(120)?,
      support: b[128],
      flags: b[129],
      result: match b[130] {
        0 => None,
        1 => Some(Outcome::Observed),
        2 => Some(Outcome::Absent),
        3 => Some(Outcome::Unknown),
        _ => return Err(Invalid),
      },
    };
    if b[131..] != [0; 5] || !next.memory.valid(next.view().map_err(Turn)?.tick) {
      return Err(Invalid);
    }
    *self = next;
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::identity::Epoch;
  use Service::*;
  type Captain = Regular<true>;
  fn clear() -> Frame {
    let mut f = Frame::default();
    f.water.visible = true;
    f
  }
  fn step(c: &mut Captain, ids: &Objects<1>, s: Service, watch: bool, id: Option<Object>) {
    let n = c.view().unwrap().tick + 1;
    c.sample(n, clear(), s, watch, id, ids).unwrap();
    assert_eq!(c.resume(1), Ok(Poll::Pending));
    assert_eq!(c.evidence(), Err(TurnError::Busy));
    assert_eq!(c.resume(3), Ok(Poll::Ready(n)));
    let bytes = c.save().unwrap();
    c.restore(&bytes).unwrap();
    assert_eq!(c.save().unwrap(), bytes);
  }
  #[test]
  fn learning_survives_gaps_but_negative_evidence_does_not() {
    let mut ids = Objects::<1>::new(WorldId::MIN, Epoch::MIN);
    let (id, h) = ids.create().unwrap();
    let mut c = Captain::new(WorldId::MIN);
    for support in [1, 2, 3, 3] {
      step(&mut c, &ids, Start, true, Some(id));
      step(&mut c, &ids, During, true, Some(id));
      step(&mut c, &ids, Cancel, false, None);
      assert_eq!(c.evidence(), Ok((Some(Outcome::Observed), support, 0)));
    }
    step(&mut c, &ids, Start, false, Some(id));
    step(&mut c, &ids, End, true, None);
    assert_eq!(c.evidence(), Ok((Some(Outcome::Unknown), 3, 0)));
    ids.retire(h).unwrap();
    let (other, _) = ids.create().unwrap();
    assert_eq!(c.sample(15, clear(), Start, true, Some(id), &ids), Err(Error::Identity));
    for support in [2, 1, 0] {
      step(&mut c, &ids, Start, true, Some(other));
      step(&mut c, &ids, End, true, None);

      assert_eq!(c.evidence(), Ok((Some(Outcome::Absent), support, 16)));
    }
    step(&mut c, &ids, Start, true, Some(other));
    step(&mut c, &ids, End, true, None);
    assert_eq!(c.evidence(), Ok((Some(Outcome::Observed), 1, 0)));
    assert_eq!(c.save().unwrap()[104], 2);
  }
  #[test]
  fn a_report_and_an_unanswered_absence_survive_together() {
    let mut ids = Objects::<1>::new(WorldId::MIN, Epoch::MIN);
    let id = ids.create().unwrap().0;
    let mut c = Captain::new(WorldId::MIN);
    for _ in 0..2 {
      step(&mut c, &ids, Start, true, Some(id));
      step(&mut c, &ids, End, true, None);
    }
    let claim = Account { speaker: 7, place: 2, observed: 5 };
    c.offer(5, clear(), claim, 6).unwrap();
    assert_eq!(c.resume(4), Ok(Poll::Ready(5)));
    let mut f = clear();
    f.speaking = true;
    f.exchange_accepted = true;
    c.sample(6, f, Start, true, None, &ids).unwrap();
    assert_eq!(c.resume(4), Ok(Poll::Ready(6)));
    step(&mut c, &ids, End, true, None);
    assert_eq!(c.evidence(), Ok((Some(Outcome::Unknown), 2, 0)));
    step(&mut c, &ids, Start, true, None);
    step(&mut c, &ids, End, true, None);
    let save = c.save().unwrap();
    assert_eq!(save[80], 3);
    assert_eq!(save[120], 9);
    for _ in 0..1000 {
      step(&mut c, &ids, Start, true, None);
      step(&mut c, &ids, End, true, None);
    }
    assert_eq!(c.save().unwrap()[80], 0);
    assert_eq!(c.evidence(), Ok((Some(Outcome::Absent), 0, 9)));
  }
  #[test]
  fn invalid_input_and_corrupt_suffix_do_not_consume_a_turn() {
    let mut ids = Objects::<1>::new(WorldId::MIN, Epoch::MIN);
    let (id, _) = ids.create().unwrap();
    let mut c = Captain::new(WorldId::MIN);
    assert_eq!(c.sample(1, clear(), End, true, None, &ids), Err(Error::Sequence));
    let foreign = Object { world: WorldId::new(2).unwrap(), ..id };
    assert_eq!(c.sample(1, clear(), Start, false, Some(foreign), &ids), Err(Error::Identity));
    assert_eq!(
      c.sample(2, clear(), Start, true, None, &ids),
      Err(Error::Turn(TurnError::WrongTick))
    );
    c.sample(1, clear(), Start, true, None, &ids).unwrap();
    assert_eq!(c.resume(0), Err(TurnError::ZeroBudget));
    assert_eq!(c.save(), Err(TurnError::Busy));
    assert_eq!(c.restore(&[]), Err(RestoreError::Turn(TurnError::Busy)));
    assert_eq!(c.submit(1, clear()), Err(Error::Turn(TurnError::Busy)));
    assert_eq!(c.resume(4), Ok(Poll::Ready(1)));
    assert_eq!(c.submit(2, clear()), Err(Error::Sequence));
    assert_eq!(c.sample(2, clear(), Cancel, true, Some(id), &ids), Err(Error::Sequence));
    step(&mut c, &ids, End, true, Some(id));
    let bytes = c.save().unwrap();
    for (at, v) in [
      (104, 0),
      (112, 3),
      (120, 1),
      (128, 4),
      (129, 1),
      (129, 8),
      (130, 4),
      (130, 0),
      (131, 1),
      (135, 1),
      (83, 1),
    ] {
      let mut bad = bytes;
      bad[at] = v;
      assert_eq!(c.restore(&bad), Err(RestoreError::Invalid));
      assert_eq!(c.save().unwrap(), bytes);
    }
    assert_eq!(c.restore(&bytes[..104]), Err(RestoreError::Length));
    let mut bad = bytes;
    bad[3] = b'2';
    assert_eq!(c.restore(&bad), Err(RestoreError::Incompatible));
    assert_eq!(
      Regular::<false>::new(WorldId::MIN).restore(&bytes),
      Err(RestoreError::Incompatible)
    );
    assert_eq!(Captain::new(foreign.world).restore(&bytes), Err(RestoreError::World));
  }
}
