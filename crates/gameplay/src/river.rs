// SPDX-License-Identifier: MIT OR Apache-2.0
//! A Life of Her Own: one fixed resident and ferry in a trusted headless fixture.
//! See RIVER.md for the RIV1 boundary. A caller supplies circumstances, not outcomes.
//! No host callbacks, allocations, ambient time, or simulation changes on observation.
use crate::{
  geography::{Conditions, DOCK, Edge, PLACES, REEDS, WILLOW, recognition, release, sense},
  identity::WorldId,
  turn::{Error as TurnError, Phase, Turn},
};
use core::task::Poll;

#[path = "curiosity.rs"]
pub mod curiosity;
#[path = "dock.rs"]
pub mod dock;

// A zero-sized implementation keeps River independent of testimony and its storage.
trait Interest {
  fn begin(&mut self, _tick: u64) {}
  fn notice(&mut self, _place: u8, _light: bool, _clear: bool) {}
  fn deliver(&mut self, _tick: u64, _frame: Frame) {}
  fn question(&self) -> Option<u8> {
    None
  }
}
impl Interest for () {}

/// Environment sample for one tick. False means absent, not a request to toggle.
/// The caller owns the sample; `submit` copies it. Safety and closures are local notices.
#[derive(Clone, Copy, Default, Debug)]
pub struct Frame {
  /// Actual current and local observation conditions. Safety gates new departures.
  pub water: Conditions,
  /// Personal time window. Daylight reopens a settled choice for the next evening.
  pub evening: bool,
  /// Has energy for a discretionary trip.
  pub rested: bool,
  /// A clear sky makes the light prediction testable.
  pub clear: bool,
  /// Known unavailable landing bits. No route search through unseen geography.
  pub closed: u16,
  /// A standing commitment she has already accepted.
  pub obligation: bool,
  /// An agreement to listen is active for this sample, not a transport duty.
  pub exchange_accepted: bool,
  /// Speech audible in that encounter now. Silence frees attention immediately.
  pub speaking: bool,
  /// Ordinary crossing requested at the dock.
  pub passenger: bool,
  /// Currently responsible for ordinary service.
  pub working: bool,
  /// Credible distress signal in the world.
  pub emergency: bool,
  /// Opportunity to perceive the passenger or signal, independent of the viewer.
  pub informed: bool,
}

/// Completed public projection for an authorized observer; never an intention or memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
  /// Last completed tick.
  pub tick: u64,
  /// Physical location, not desired destination.
  pub position: u8,
  /// Under power at release, before cutting the engine.
  pub engine: bool,
}

/// First checkpoint rejection. No change to live state or trace on rejection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreError {
  /// Finish the accepted turn first, or replace a faulted instance.
  Turn(TurnError),
  /// Wrong record length for this profile.
  Length,
  /// Wrong revision or specialization.
  Incompatible,
  /// Cannot transfer a different world into this instance.
  World,
  /// Noncanonical encoding or inconsistent retained state.
  Invalid,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Activity {
  #[default]
  Free,
  Settled,
  Waiting,
  Committed,
  Powered,
  Drifting,
  Landed,
}
use Activity::*;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
struct Life {
  position: u8,
  target: u8,
  activity: Activity,
  chart: bool,
  recognized: u16,
  // Only landings 1..=3 have routes; other slots stay canonical zero.
  attachment: [u8; PLACES],
  expectation: [u8; 8],
  // Newest first: place, evidence bits (light, clear). Zero place is empty.
  memories: [[u8; 2]; 8],
}

#[inline(never)]
fn learn_attachment(value: &mut u8, light: bool, clear: bool) {
  // Cloud cover removes the opportunity, not the value of past visits.
  if light {
    *value = value.saturating_add(2);
  } else if clear {
    *value = value.saturating_sub(1);
  }
}

#[inline(never)]
fn choose<const A: bool>(life: &Life, frame: Frame, question: Option<u8>) -> Option<u8> {
  let mut best = None;
  let mut score = 0;
  let mut novel = None;
  for place in WILLOW..=REEDS {
    let bit = recognition(place)?;
    if frame.closed & bit != 0 {
      continue;
    }
    if life.recognized & bit == 0 {
      novel.get_or_insert(place);
      continue;
    }
    let i = usize::from(place);
    let expected = frame.clear && life.expectation[i] > 0;
    let interest = u16::from(expected) + if A { u16::from(life.attachment[i]) } else { 0 };
    if interest > score {
      best = Some(place);
      score = interest;
    }
  }
  best.or_else(|| question.filter(|p| frame.closed & (1 << p) == 0)).or(novel)
}

#[derive(Default)]
struct Trace {
  tags: [u8; 2],
  len: usize,
}
impl Trace {
  fn push(&mut self, tag: u8) -> bool {
    let Some(slot) = self.tags.get_mut(self.len) else { return false };
    *slot = tag;
    self.len += 1;
    true
  }
}

impl Life {
  fn notice<const A: bool>(
    &mut self,
    frame: Frame,
    trace: &mut Trace,
    interest: &mut impl Interest,
  ) -> bool {
    // Listening competes with incidental light, not navigation or duty signals.
    if self.activity != Landed || (frame.exchange_accepted && frame.speaking) {
      return true;
    }
    let Some(light) = sense(self.position, frame.water) else { return true };
    let Some(bit) = recognition(self.position) else { return false };
    self.record::<A>(bit, light, frame.clear);
    interest.notice(self.position, light, frame.clear);
    trace.push(5)
  }

  fn record<const A: bool>(&mut self, bit: u16, light: bool, clear: bool) {
    self.recognized |= bit;
    self.memories.rotate_right(1);
    self.memories[0] = [self.position, u8::from(light) | (u8::from(clear) << 1)];
    let i = usize::from(self.position);
    if clear {
      let confidence = &mut self.expectation[i];
      *confidence = if light { confidence.saturating_add(1) } else { confidence.saturating_sub(1) };
    }
    if A {
      learn_attachment(&mut self.attachment[i], light, clear);
    }
  }

  // A full ring may have lost the history that established an association.
  // Until then the complete set of observations must reproduce every summary.
  fn consistent<const A: bool>(&self, tick: u64) -> bool {
    let mut replay = Self::default();
    let mut count = 0;
    for &[place, flags] in self.memories.iter().rev() {
      if place != 0 {
        count += 1;
        replay.position = place;
        replay.record::<A>(1 << place, flags & 1 != 0, flags & 2 != 0);
      }
    }
    let progress = match self.activity {
      Committed => 1,
      Powered => 2,
      Drifting => 3,
      Landed => 4,
      Free | Settled | Waiting => 0,
    };
    // Each observation needs four transitions followed by the sense phase.
    if tick < count * 5 + progress || (self.chart && tick < 4) {
      return false;
    }
    if count == 8 {
      return true;
    }
    self.recognized == replay.recognized
      && self.expectation == replay.expectation
      && self.attachment == replay.attachment
  }

  fn settle(&mut self, evening: bool) {
    self.position = DOCK;
    self.target = DOCK;
    self.activity = if evening { Settled } else { Free };
  }

  fn decide<const A: bool>(
    &mut self,
    frame: Frame,
    duty: Option<u8>,
    trace: &mut Trace,
    question: Option<u8>,
  ) -> bool {
    // Priority at the last decision boundary, including before the first motion.
    // A trip in progress always has a safe powered recall edge in this fixture.
    let travelling = matches!(self.activity, Committed | Powered | Drifting | Landed);
    let closed = frame.closed & (1 << self.target) != 0;
    if travelling && (duty.is_some() || !frame.water.safe || closed || !frame.evening) {
      self.settle(frame.evening);
      return trace.push(duty.unwrap_or(10));
    }
    if !travelling {
      if !frame.evening {
        self.activity = Free;
        return true;
      }
      if self.activity == Settled {
        return true;
      }
      if let Some(reason) = duty {
        self.activity = Settled;
        return trace.push(reason);
      }
      if !frame.rested {
        self.activity = Settled;
        return true;
      }
      if !frame.water.safe {
        self.activity = Waiting;
        return true;
      }
    }
    match self.activity {
      Free | Waiting => {
        if let Some(target) = choose::<A>(self, frame, question) {
          self.activity = Committed;
          self.target = target;
          trace.push(1)
        } else {
          self.activity = Settled;
          true
        }
      }
      Committed => {
        let Some(spot) = release(self.target, self.chart) else { return false };
        let Some(p) = Edge::PowerTo(spot).traverse(self.position, false) else { return false };
        self.position = p;
        self.activity = Powered;
        trace.push(2)
      }
      Powered => {
        self.activity = Drifting;
        trace.push(3)
      }
      Drifting => {
        let Some(p) = Edge::Drift.traverse(self.position, frame.water.changed) else {
          return false;
        };
        // Navigation fixes are separate from seeing light. Infer the chart from
        // the route actually travelled, not the host's current flag on a later tick.
        self.chart = release(p, false) != Some(self.position);
        self.position = p;
        self.activity = Landed;
        trace.push(4)
      }
      Landed => {
        if Edge::Return.traverse(self.position, false) != Some(DOCK) {
          return false;
        }
        self.settle(frame.evening);
        trace.push(6)
      }
      Settled => true,
    }
  }
}

/// Single trusted owner of one headless river. `A` selects attachment at build time.
/// See `crates/gameplay/examples/evening.rs`. No host permissions are issued here.
pub struct River<const A: bool> {
  world: WorldId,
  turn: Turn<Frame>,
  life: Life,
  duty: Option<u8>,
  trace: Trace,
}
impl<const A: bool> River<A> {
  /// Begin at the dock with a normal chart, no memories and no assigned favorite.
  pub fn new(world: WorldId) -> Self {
    Self { world, turn: Turn::new(0), life: Life::default(), duty: None, trace: Trace::default() }
  }
  /// Accept the next world sample once. On rejection the caller may correct and retry.
  pub fn submit(&mut self, tick: u64, frame: Frame) -> Result<(), TurnError> {
    self.turn.submit(tick, frame)?;
    self.trace.len = 0;
    Ok(())
  }
  /// Spend a positive allowance on at most four phases. Pending requires resume only.
  pub fn resume(&mut self, allowance: u32) -> Result<Poll<u64>, TurnError> {
    self.advance(allowance, &mut ())
  }
  fn advance(
    &mut self,
    allowance: u32,
    interest: &mut impl Interest,
  ) -> Result<Poll<u64>, TurnError> {
    self.turn.resume(allowance, |tick, frame, phase| match phase {
      Phase::Input => {
        interest.begin(tick);
        self.duty = None;
        true
      }
      Phase::Sense => self.life.notice::<A>(frame, &mut self.trace, interest),
      Phase::Deliver => {
        interest.deliver(tick, frame);
        self.duty = if frame.informed && frame.emergency {
          Some(7)
        } else if frame.obligation {
          Some(8)
        } else if frame.informed && frame.working && frame.passenger {
          Some(9)
        } else {
          None
        };
        true
      }
      Phase::Decide => {
        self.life.decide::<A>(frame, self.duty, &mut self.trace, interest.question())
      }
    })
  }
  /// Copy a completed public projection. The host must authorize its use separately.
  pub fn view(&self) -> Result<View, TurnError> {
    Ok(View {
      tick: self.turn.completed()?,
      position: self.life.position,
      engine: self.life.activity == Powered,
    })
  }
  /// Trusted research trace for this completed tick only, never a public camera feed.
  pub fn events(&self) -> Result<&[u8], TurnError> {
    self.turn.completed()?;
    Ok(&self.trace.tags[..self.trace.len])
  }
  /// Return one canonical RIV1 fixture checkpoint. No events or future weather included.
  pub fn save(&self) -> Result<[u8; 80], TurnError> {
    let tick = self.turn.completed()?;
    let s = &self.life;
    let mut out = [0; 80];
    out[..4].copy_from_slice(b"RIV1");
    out[4] = u8::from(A);
    out[5..21].copy_from_slice(&self.world.get().to_be_bytes());
    out[21..29].copy_from_slice(&tick.to_le_bytes());
    out[29..33].copy_from_slice(&[s.position, s.target, s.activity as u8, u8::from(s.chart)]);
    out[33..35].copy_from_slice(&s.recognized.to_le_bytes());
    out[35..51].copy_from_slice(&s.attachment);
    out[51..59].copy_from_slice(&s.expectation);
    for (dst, item) in out[59..75].as_chunks_mut::<2>().0.iter_mut().zip(s.memories) {
      dst.copy_from_slice(&item);
    }
    Ok(out)
  }
  /// Replace a compatible trusted checkpoint only at rest. Malformed or foreign records
  /// leave this session intact. A successful restore has no new events; submit tick n+1.
  pub fn restore(&mut self, raw: &[u8]) -> Result<(), RestoreError> {
    use RestoreError::*;
    self.turn.completed().map_err(Turn)?;
    let b: &[u8; 80] = raw.try_into().map_err(|_| Length)?;
    if &b[..4] != b"RIV1" || b[4] != u8::from(A) {
      return Err(Incompatible);
    }
    if b[5..21] != self.world.get().to_be_bytes() {
      return Err(World);
    }
    let tick = u64::from_le_bytes(b[21..29].try_into().map_err(|_| Length)?);
    let activity = *[Free, Settled, Waiting, Committed, Powered, Drifting, Landed]
      .get(usize::from(b[31]))
      .ok_or(Invalid)?;
    let mut s = Life {
      position: b[29],
      target: b[30],
      activity,
      chart: b[32] == 1,
      recognized: u16::from_le_bytes([b[33], b[34]]),
      ..Life::default()
    };
    if b[32] > 1 || b[75..].iter().any(|&x| x != 0) || s.recognized & !0b1110 != 0 {
      return Err(Invalid);
    }
    let landing = |p| (WILLOW..=REEDS).contains(&p);
    let valid = match activity {
      Free | Settled | Waiting => s.position == DOCK && s.target == DOCK,
      Committed => s.position == DOCK && landing(s.target),
      Powered | Drifting => release(s.target, s.chart) == Some(s.position),
      Landed => {
        landing(s.target)
          && landing(s.position)
          && [false, true]
            .into_iter()
            .any(|old| release(s.target, old) == release(s.position, s.chart))
      }
    };
    if !valid {
      return Err(Invalid);
    }
    s.attachment.copy_from_slice(&b[35..51]);
    s.expectation.copy_from_slice(&b[51..59]);
    for i in 0..PLACES {
      if (!A || s.recognized & (1 << i) == 0) && s.attachment[i] != 0 {
        return Err(Invalid);
      }
      if s.recognized & (1 << i) == 0 && s.expectation.get(i).is_some_and(|&x| x != 0) {
        return Err(Invalid);
      }
    }
    let mut empty = false;
    for (dst, pair) in s.memories.iter_mut().zip(b[59..75].as_chunks::<2>().0.iter()) {
      if pair == &[0, 0] {
        empty = true;
        continue;
      }
      if empty || !landing(pair[0]) || pair[1] > 3 || s.recognized & (1 << pair[0]) == 0 {
        return Err(Invalid);
      }
      dst.copy_from_slice(pair);
    }
    if (tick == 0 && s != Life::default()) || !s.consistent::<A>(tick) {
      return Err(Invalid);
    }
    self.life = s;
    self.turn = crate::turn::Turn::new(tick);
    self.trace = Trace::default();
    self.duty = None;
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::geography::REACH;

  fn launch() -> River<true> {
    River::new(WorldId::MIN)
  }
  fn dusk() -> Frame {
    Frame {
      evening: true,
      rested: true,
      clear: true,
      water: Conditions { safe: true, visible: true, ..Conditions::default() },
      ..Frame::default()
    }
  }
  fn step(r: &mut River<true>, frame: Frame) {
    let tick = r.turn.completed().unwrap() + 1;
    r.submit(tick, frame).unwrap();
    assert_eq!(r.resume(4), Ok(Poll::Ready(tick)));
  }
  fn visit(r: &mut River<true>, p: u8, light: bool, clear: bool) {
    let mut f = dusk();
    f.clear = clear;
    f.water.lit = if light { 1 << p } else { 0 };
    f.closed = !(1 << p);
    for _ in 0..5 {
      step(r, f);
    }
    assert_eq!(r.events(), Ok(&[5, 6][..]));
    step(r, Frame::default());
  }

  #[test]
  fn identical_free_evening_different_histories() {
    for p in [WILLOW, REACH, REEDS] {
      let mut r = launch();
      for q in WILLOW..=REEDS {
        visit(&mut r, q, p == q, true);
      }
      let mut cloudy = dusk();
      cloudy.clear = false;
      step(&mut r, cloudy);
      assert_eq!(r.life.target, p);
      assert_eq!(r.view().unwrap().position, DOCK);
    }
  }

  #[test]
  fn an_episode_can_be_forgotten_without_losing_its_influence() {
    let mut r = launch();
    visit(&mut r, WILLOW, true, true);
    for _ in 0..8 {
      visit(&mut r, WILLOW, false, false);
    }
    assert_eq!(r.life.memories, [[WILLOW, 0]; 8]);
    assert_eq!(r.life.expectation[1], 1);
    assert_eq!(r.life.attachment[1], 2);
    visit(&mut r, WILLOW, false, true);
    assert_eq!(r.life.expectation[1], 0);
    assert_eq!(r.life.attachment[1], 1);
    visit(&mut r, WILLOW, false, true);
    assert_eq!(r.life.attachment[1], 0);
    visit(&mut r, REACH, true, true);
    step(&mut r, dusk());
    assert_eq!(r.life.target, REACH);
  }

  #[test]
  fn no_evidence_from_hidden_light_or_a_camera() {
    let mut sealed = launch();
    let mut watched = launch();
    let mut f = dusk();
    f.water.visible = false;
    f.water.lit = u16::MAX;
    for _ in 0..5 {
      step(&mut sealed, f);
      step(&mut watched, f);
      for _ in 0..7 {
        watched.view().unwrap();
      }
      assert_eq!(sealed.save(), watched.save());
      assert_eq!(sealed.events(), watched.events());
    }
    assert_eq!(sealed.events(), Ok(&[6][..]));
    assert_eq!(sealed.life.recognized, 0);
    assert_eq!(sealed.life.attachment, [0; 16]);
  }

  #[test]
  fn attention_is_latched_but_neither_darkness_nor_a_duty() {
    let mut r = launch();
    visit(&mut r, WILLOW, true, true);
    for _ in 0..4 {
      step(&mut r, dusk());
    }
    let before = r.save().unwrap();
    for (accepted, speaking, visible, emergency, informed, expected) in [
      (true, true, true, false, true, &[6][..]),
      (true, false, true, false, true, &[5, 6]),
      (false, true, true, false, true, &[5, 6]),
      (false, false, false, false, true, &[6]),
      (true, true, false, false, true, &[6]),
      (true, true, true, true, false, &[6]),
      (true, true, true, true, true, &[7]),
    ] {
      r.restore(&before).unwrap();
      let mut f = Frame {
        exchange_accepted: accepted,
        speaking,
        passenger: true,
        emergency,
        informed,
        ..dusk()
      };
      f.water.visible = visible;
      let tick = r.view().unwrap().tick + 1;
      r.submit(tick, f).unwrap();
      assert_eq!(r.resume(1), Ok(Poll::Pending));
      assert_eq!(r.submit(tick, dusk()), Err(TurnError::Busy));
      assert_eq!(r.resume(1), Ok(Poll::Pending));
      assert_eq!(r.save(), Err(TurnError::Busy));
      assert_eq!(r.view(), Err(TurnError::Busy));
      assert_eq!(r.resume(2), Ok(Poll::Ready(tick)));
      assert_eq!(r.events().unwrap(), expected);
      let after = r.save().unwrap();
      if expected.contains(&5) {
        assert_eq!(r.life.attachment[1], 1);
        assert_eq!(r.life.expectation[1], 0);
      } else {
        assert_eq!(after[33..75], before[33..75]);
      }
    }
  }

  #[test]
  fn attention_returns_without_replaying_missed_light() {
    let mut sealed = launch();
    let mut watched = launch();
    let mut f = Frame { exchange_accepted: true, speaking: true, ..dusk() };
    f.water.lit = 1 << WILLOW;
    for _ in 0..5 {
      step(&mut sealed, f);
      step(&mut watched, f);
      watched.view().unwrap();
      assert_eq!(sealed.events(), watched.events());
      assert_eq!(sealed.save(), watched.save());
    }
    assert_eq!(sealed.events().unwrap(), &[6]);
    assert_eq!(sealed.save().unwrap()[33..75], [0; 42]);
    step(&mut sealed, Frame::default());
    f.speaking = false;
    f.water.lit = 0;
    for _ in 0..5 {
      step(&mut sealed, f);
    }
    assert_eq!(sealed.events().unwrap(), &[5, 6]);
    assert_eq!(sealed.life.memories[0], [WILLOW, 2]);
    assert_eq!(sealed.life.memories[1], [0, 0]);
    assert_eq!(sealed.life.attachment[1], 0);
  }

  #[test]
  fn not_tonight_is_not_wait_until_safe() {
    let mut tired = launch();
    let mut waiting = launch();
    let mut unsafe_water = dusk();
    unsafe_water.water.safe = false;
    step(&mut tired, Frame { rested: false, ..dusk() });
    step(&mut waiting, unsafe_water);
    assert_eq!(tired.view(), waiting.view());
    for (r, expected) in [(&mut tired, &[][..]), (&mut waiting, &[1][..])] {
      let saved = r.save().unwrap();
      r.restore(&saved).unwrap();
      step(r, dusk());
      assert_eq!(r.events(), Ok(expected));
    }
    step(&mut tired, Frame::default());
    step(&mut tired, dusk());
    assert_eq!(tired.events(), Ok(&[1][..]));
  }

  #[test]
  fn responsibilities_only_interrupt_when_known_and_applicable() {
    let ordinary = Frame { informed: true, passenger: true, ..dusk() };
    let work = Frame { working: true, ..ordinary };
    let accepted = Frame { obligation: true, informed: false, ..work };
    let emergency = Frame { emergency: true, informed: true, ..accepted };
    for (f, tag) in [
      (ordinary, 2),
      (work, 9),
      (accepted, 8),
      (emergency, 7),
      (Frame { informed: false, emergency: true, ..dusk() }, 2),
      (Frame { closed: 2, ..dusk() }, 10),
    ] {
      let mut r = launch();
      step(&mut r, dusk());
      step(&mut r, f);
      assert_eq!(r.events().unwrap(), &[tag]);
      assert_eq!(r.view().unwrap().engine, tag == 2);
    }
    for stage in 1..=4 {
      let mut r = launch();
      for _ in 0..stage {
        step(&mut r, dusk());
      }
      step(&mut r, emergency);
      assert_eq!(r.events().unwrap().last(), Some(&7));
      assert_eq!(r.view().unwrap().position, DOCK);
    }
  }

  #[test]
  fn committed_is_not_unmade_or_repeated() {
    let mut r = launch();
    let before = r.save().unwrap();
    r.submit(1, dusk()).unwrap();
    assert_eq!(r.resume(0), Err(TurnError::ZeroBudget));
    for _ in 0..3 {
      assert_eq!(r.resume(1), Ok(Poll::Pending));
      assert_eq!(r.save(), Err(TurnError::Busy));
      assert_eq!(r.view(), Err(TurnError::Busy));
      assert_eq!(r.events(), Err(TurnError::Busy));
      assert_eq!(r.restore(&before), Err(RestoreError::Turn(TurnError::Busy)));
      assert_eq!(r.submit(1, Frame::default()), Err(TurnError::Busy));
    }
    assert_eq!(r.resume(1), Ok(Poll::Ready(1)));
    let saved = r.save().unwrap();
    assert_eq!(r.events().unwrap(), &[1]);
    r.restore(&saved).unwrap();
    assert!(r.events().unwrap().is_empty());
    step(&mut r, dusk());
    assert_eq!(r.events().unwrap(), &[2]);
  }

  #[test]
  fn bad_records_do_not_replace_live_state_or_events() {
    use RestoreError::*;
    let mut r = launch();
    step(&mut r, dusk());
    let save = r.save().unwrap();
    for end in 0..80 {
      assert_eq!(r.restore(&save[..end]), Err(Length));
    }
    assert_eq!(r.restore(&[0; 81]), Err(Length));
    for (i, n, why) in [
      (0, 0, Incompatible),
      (4, 0, Incompatible),
      (5, 1, World),
      (29, 1, Invalid),
      (30, 0, Invalid),
      (31, 255, Invalid),
      (32, 2, Invalid),
      (34, 1, Invalid),
      (35, 1, Invalid),
      (51, 1, Invalid),
      (59, 255, Invalid),
      (65, 2, Invalid),
      (79, 1, Invalid),
    ] {
      let mut bad = save;
      bad[i] = n;
      assert_eq!(r.restore(&bad), Err(why));
      assert_eq!(r.save(), Ok(save));
      assert_eq!(r.events().unwrap(), &[1]);
    }
    r.restore(&save).unwrap();
    let mut exhausted = save;
    exhausted[21..29].copy_from_slice(&u64::MAX.to_le_bytes());
    r.restore(&exhausted).unwrap();
    assert_eq!(r.submit(0, dusk()), Err(TurnError::TimeExhausted));
  }

  #[test]
  fn intact_history_must_explain_the_summary() {
    let mut r = launch();
    visit(&mut r, REACH, true, true);
    let saved = r.save().unwrap();
    for (offset, value) in [(21, 4), (37, 1), (53, 0), (60, 2), (59, 0)] {
      let mut bad = saved;
      bad[offset] = value;
      assert_eq!(r.restore(&bad), Err(RestoreError::Invalid));
      assert_eq!(r.save().unwrap(), saved);
    }
    for _ in 0..300 {
      visit(&mut r, REACH, true, true);
    }
    assert_eq!((r.life.attachment[2], r.life.expectation[2]), (255, 255));
    let saturated = r.save().unwrap();
    r.restore(&saturated).unwrap();
    assert_eq!(r.save().unwrap(), saturated);
  }

  #[test]
  fn clear_sky_prediction_does_not_require_attachment() {
    let mut r = River::<false>::new(WorldId::MIN);
    let mut f = dusk();
    f.water.lit = 2;
    for tick in 1..=6 {
      r.submit(tick, if tick == 6 { Frame::default() } else { f }).unwrap();
      assert_eq!(r.resume(4), Ok(Poll::Ready(tick)));
    }
    let save = r.save().unwrap();
    assert_eq!(launch().restore(&save), Err(RestoreError::Incompatible));
    for (clear, target) in [(true, WILLOW), (false, REACH)] {
      r.restore(&save).unwrap();
      r.submit(7, Frame { clear, ..f }).unwrap();
      assert_eq!(r.resume(4), Ok(Poll::Ready(7)));
      assert_eq!(r.life.target, target);
    }
  }
}
