// SPDX-License-Identifier: MIT OR Apache-2.0
//! Trusted headless owner. Hand residents only the result of `observe`, not
//! the owner, telemetry or save access. No ambient time, heap, or host calls.
use crate::{
  capacity::{Capacity, Counts, Resource, Usage},
  checkpoint::{self, Snapshot},
  events::{Event, Events},
  identity::{Epoch, Epochs, WorldId},
  knowledge::{COLLAPSE, Condition},
  observation::{Dock, View},
  participation::{self, Action, Grant, Grants, Mode, Principal, Request, Right},
  turn::{self, Phase, Turn},
};
use core::task::Poll;

/// First failed operation. Only a faulted turn requires discarding the owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
  /// Execution or tick rejection.
  Turn(turn::Error),
  /// First insufficient resource.
  Capacity(Capacity),
  /// Authorization, command or lease rejection.
  Permission(participation::Error),
  /// Invalid candidate, current world unchanged.
  Restore(checkpoint::Error),
  /// No newer session available.
  EpochExhausted,
}
impl From<turn::Error> for Error {
  fn from(e: turn::Error) -> Self {
    Self::Turn(e)
  }
}
impl From<participation::Error> for Error {
  fn from(e: participation::Error) -> Self {
    Self::Permission(e)
  }
}
impl From<Capacity> for Error {
  fn from(e: Capacity) -> Self {
    Self::Capacity(e)
  }
}

/// One instance of the fixed four-role proof. `REPORT` selects delivery at
/// compile time. The host supplies one persistent epoch issuer for all sessions.
pub struct Ferry<const REPORT: bool> {
  state: Snapshot<REPORT>,
  cursor: Turn<Option<Action>>,
  trace: Events,
  grants: Grants,
  epoch: Epoch,
  mode: Mode,
  usage: Usage,
}
impl<const REPORT: bool> Ferry<REPORT> {
  /// Start a newly registered world. Check capacity before consuming an epoch.
  pub fn new(world: WorldId, epochs: &mut Epochs, mode: Mode, offered: Counts) -> Result<Self, Error> {
    let usage = Counts::required(REPORT, mode).reserve(offered)?;
    let epoch = epochs.issue().map_err(|_| Error::EpochExhausted)?;
    Ok(Self::start(Snapshot::initial(world), epoch, mode, usage))
  }
  fn start(state: Snapshot<REPORT>, epoch: Epoch, mode: Mode, usage: Usage) -> Self {
    let mut ferry = Self {
      cursor: Turn::new(state.tick),
      trace: Events::default(),
      grants: Grants::new(state.world, epoch, mode),
      state,
      epoch,
      mode,
      usage,
    };
    ferry.sample(0);
    ferry
  }
  fn sample(&mut self, commands: usize) {
    self.usage.record(Counts([
      4,
      2,
      self.state.knowledge.report.due().is_some() as usize,
      commands,
      self.trace.ordered().len(),
    ]));
  }
  /// Trusted lifecycle diagnostics only. Never use these for resident decisions.
  pub fn usage(&self) -> Usage {
    self.usage
  }
  /// Read a completed tick number. Pending calls return Busy.
  pub fn tick(&self) -> Result<u64, Error> {
    Ok(self.cursor.completed()?)
  }
  /// Apply host policy before this call. Intervals are half-open.
  pub fn grant(&mut self, owner: Principal, right: Right, first: u64, end: u64) -> Result<Grant, Error> {
    let tick = self.tick()?;
    Ok(self.grants.issue(tick, owner, right, first, end)?)
  }
  /// A release never changes the consequences of accepted actions.
  pub fn revoke(&mut self, token: Grant) -> Result<(), Error> {
    self.tick()?;
    Ok(self.grants.revoke(token)?)
  }
  /// Copy one permitted dock or operator view, never the unfinished tick.
  pub fn observe(&self, owner: Principal, token: Grant, right: Right) -> Result<View, Error> {
    let dock = Dock { tick: self.tick()?, help: self.state.help };
    Ok(dock.project_view(&self.grants, owner, token, right, self.state.knowledge.operator)?)
  }
  /// Test-only full observation; copies survive advancement. No event consumption.
  pub fn research(&self, owner: Principal, token: Grant) -> Result<(Snapshot<REPORT>, Events), Error> {
    self.grants.check(self.tick()?, owner, token, Right::Research)?;
    Ok((self.state, self.trace))
  }
  /// Empty is explicit, not missing input. No authorization path is needed.
  pub fn empty(&mut self, tick: u64) -> Result<(), Error> {
    self.accept(tick, None)
  }
  /// Copy one normalized action or accept an explicit empty batch. Record
  /// the returned action and target tick, never the host token, for replay.
  pub fn submit(&mut self, tick: u64, batch: &[Request]) -> Result<Option<Action>, Error> {
    self.cursor.check(tick)?;
    Resource::Commands.check(batch.len(), (self.mode == Mode::Participatory) as usize)?;
    let action = batch.first().map(|r| self.grants.authorize_command(tick, *r)).transpose()?;
    self.accept(tick, action)?;
    Ok(action)
  }
  fn accept(&mut self, tick: u64, action: Option<Action>) -> Result<(), Error> {
    self.cursor.submit(tick, action)?;
    self.trace = Events::default();
    self.sample(action.is_some() as usize);
    Ok(())
  }
  /// Certify nine explicitly empty batches at launch. Only for callers that
  /// need no intermediate reads; each skipped tick's event list is empty.
  pub fn empty_prefix(&mut self, _: [(); 9]) -> Result<(), Error> {
    if self.tick()? != 0 {
      return Err(turn::Error::WrongTick.into());
    }
    self.cursor = Turn::new(9);
    self.state.tick = 9;
    Ok(())
  }
  /// Advance private work. On Pending call again without input; on Ready
  /// copy any desired observations before accepting the next tick.
  pub fn resume(&mut self, allowance: u32) -> Result<Poll<u64>, Error> {
    let state = &mut self.state;
    let events = &mut self.trace;
    let usage = &mut self.usage;
    let progress = self.cursor.resume(allowance, |tick, action, phase| {
      let ok = match phase {
        Phase::Input => match action {
          Some(Action::Repair) => {
            state.crossing = Condition::Open;
            events.push(Event::Repaired)
          }
          Some(Action::Hold) => events.push(Event::Held),
          None => true,
        },
        Phase::Sense if tick == COLLAPSE => {
          state.crossing = Condition::Impassable;
          state.knowledge.witness_collapse();
          events.push(Event::Collapse)
            && events.push(Event::Seen)
            && (!REPORT || (state.knowledge.send_warning() && events.push(Event::Sent)))
        }
        Phase::Deliver if REPORT && state.knowledge.report.due() == Some(tick) => {
          state.knowledge.receive(tick) && events.push(Event::Received)
        }
        Phase::Decide if state.knowledge.requests_help(tick, action == Some(Action::Hold)) => {
          state.help = true;
          events.push(Event::Help)
        }
        _ => true,
      };
      usage.record(Counts([
        4,
        2,
        state.knowledge.report.due().is_some() as usize,
        action.is_some() as usize,
        events.ordered().len(),
      ]));
      ok
    })?;
    if let Poll::Ready(tick) = progress {
      self.state.tick = tick;
      self.sample(0);
    }
    Ok(progress)
  }
  /// Trusted persistence only. No output on lifecycle or size rejection.
  pub fn save(&self, dst: &mut [u8]) -> Result<(), Error> {
    self.tick()?;
    Ok(self.state.save(dst)?)
  }
  /// Validate independently, then replace once. The host must check save
  /// provenance and supply its original epoch issuer. No grants cross over.
  pub fn restore(&mut self, src: &[u8], staging: usize, epochs: &mut Epochs) -> Result<(), Error> {
    self.tick()?;
    let state = Snapshot::decode(self.state.world, src, staging).map_err(|e| match e {
      checkpoint::Error::Capacity(c) => Error::Capacity(c),
      other => Error::Restore(other),
    })?;
    let usage = self.usage.required.reserve(self.usage.reserved)?;
    let epoch = epochs.issue().map_err(|_| Error::EpochExhausted)?;
    if epoch <= self.epoch {
      return Err(Error::EpochExhausted);
    }
    *self = Self::start(state, epoch, self.mode, usage);
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::knowledge::Source;
  use crate::observation::Account;
  const P: Principal = Principal::MIN;
  fn start<const R: bool>(epochs: &mut Epochs, mode: Mode) -> Ferry<R> {
    Ferry::new(WorldId::MIN, epochs, mode, Counts::required(R, mode)).unwrap()
  }
  fn finish<const R: bool>(f: &mut Ferry<R>, budget: u32) {
    while f.resume(budget).unwrap().is_pending() {}
  }
  fn run<const R: bool>(repair: bool, hold: bool, budget: u32) -> [u8; 64] {
    let mut f = start::<R>(&mut Epochs::default(), Mode::Participatory);
    let grants = [Right::Repair, Right::Control, Right::Dock, Right::Operator, Right::Research]
      .map(|r| f.grant(P, r, 0, 15).unwrap());
    for tick in 1..=14 {
      let code = match tick {
        11 if repair => 1,
        13 if hold => 2,
        _ => 0,
      };
      if code == 0 {
        f.empty(tick).unwrap();
      } else {
        let req = Request { caller: P, grant: grants[code as usize - 1], code };
        assert!(matches!(f.submit(tick, &[req, req]), Err(Error::Capacity(_))));
        assert_eq!(f.submit(tick, &[req]).unwrap().unwrap() as u8, code);
      }
      let busy = Error::Turn(turn::Error::Busy);
      assert_eq!(f.revoke(grants[0]), Err(busy));
      assert_eq!(f.research(P, grants[4]), Err(busy));
      assert_eq!(f.observe(P, grants[2], Right::Dock), Err(busy));
      let mut dst = [87; 64];
      assert_eq!(f.save(&mut dst), Err(busy));
      assert_eq!(dst, [87; 64]);
      finish(&mut f, budget);
      let (state, events) = f.research(P, grants[4]).unwrap();
      let expected: &[u8] = match tick {
        10 if R => &[1, 2, 3],
        10 => &[1, 2],
        11 if repair => &[4],
        12 if R => &[5],
        13 if hold => &[7],
        13 if R => &[6],
        _ => &[],
      };
      assert!(events.ordered().iter().map(|e| *e as u8).eq(expected.iter().copied()));
      let dock = Dock { tick, help: R && tick >= 13 && !hold };
      assert_eq!(state.crossing == Condition::Impassable, tick == 10 || (tick > 10 && !repair));
      assert_eq!(f.observe(P, grants[2], Right::Dock), Ok(View::Public(dock)));
      let warned = R && tick >= 12;
      let personal = Account {
        dock,
        condition: if warned { Condition::Impassable } else { Condition::Open },
        source: if warned { Source::Witness } else { Source::Direct },
        learned: if warned { 12 } else { 0 },
      };
      assert_eq!(f.observe(P, grants[3], Right::Operator), Ok(View::Personal(personal)));
    }
    let mut dst = [0; 64];
    f.save(&mut dst).unwrap();
    dst
  }
  #[test]
  fn budgets_views_and_replay() {
    for repair in [false, true] {
      for hold in [false, true] {
        for budget in [1, 2, 3, 4, u32::MAX] {
          assert_eq!(run::<true>(repair, hold, budget), run::<true>(repair, hold, 1));
          assert_eq!(run::<false>(repair, hold, budget), run::<false>(repair, hold, 1));
        }
      }
    }
  }
  #[test]
  fn moving_delivery_moves_the_only_decision() {
    for (delivery, decision) in [(11, 12), (17, 18)] {
      let mut f = start::<true>(&mut Epochs::default(), Mode::Unattended);
      f.empty_prefix([(); 9]).unwrap();
      f.empty(10).unwrap();
      finish(&mut f, 1);
      // Change only transit time, not the observation or the F29/1 save format.
      let mail = &mut f.state.knowledge.report;
      let warning = mail.deliver(12).unwrap();
      mail.send(10, delivery, warning).unwrap();
      for tick in 11..=20 {
        f.empty(tick).unwrap();
        finish(&mut f, 1);
        let expected: &[Event] = if tick == delivery {
          &[Event::Received]
        } else if tick == decision {
          &[Event::Help]
        } else {
          &[]
        };
        assert_eq!(f.trace.ordered(), expected);
        assert_eq!(f.state.help, tick >= decision);
        let belief = f.state.knowledge.operator;
        assert_eq!(belief.learned, if tick >= delivery { delivery } else { 0 });
        assert_eq!(belief.observed, if tick >= delivery { 10 } else { 0 });
      }
    }
  }
  #[test]
  fn save_in_transit_then_resume_without_stale_privileges() {
    let mut epochs = Epochs::default();
    let mut f = start::<true>(&mut epochs, Mode::Sealed);
    let old = f.grant(P, Right::Research, 0, 100).unwrap();
    f.empty_prefix([(); 9]).unwrap();
    assert!(f.empty_prefix([(); 9]).is_err());
    for tick in 10..=11 {
      f.empty(tick).unwrap();
      finish(&mut f, 1);
    }
    let mut save = [0; 64];
    f.save(&mut save).unwrap();
    let mut bad = save;
    bad[40] = 0;
    let before = f.research(P, old).unwrap();
    assert_eq!(f.restore(&bad, 1, &mut epochs), Err(Error::Restore(checkpoint::Error::InvalidState)));
    assert!(matches!(f.restore(&save, 0, &mut epochs), Err(Error::Capacity(_))));
    assert_eq!(f.research(P, old), Ok(before));
    for _ in 0..10_000 {
      f.restore(&save, 1, &mut epochs).unwrap();
      let fresh = f.grant(P, Right::Research, 0, 100).unwrap();
      assert_eq!(f.research(P, old), Err(Error::Permission(participation::Error::Denied)));
      assert!(f.research(P, fresh).unwrap().1.ordered().is_empty());
      f.empty(12).unwrap();
      finish(&mut f, 3);
      assert_eq!(f.research(P, fresh).unwrap().1.ordered(), [Event::Received]);
    }
    f.save(&mut save).unwrap();
    f.restore(&save, 1, &mut epochs).unwrap();
    let fresh = f.grant(P, Right::Research, 0, 100).unwrap();
    assert!(f.research(P, fresh).unwrap().1.ordered().is_empty());
    f.empty(13).unwrap();
    finish(&mut f, 1);
    assert_eq!(f.research(P, fresh).unwrap().1.ordered(), [Event::Help]);
  }
  #[test]
  fn unattended_and_skip_have_the_same_history() {
    let mut epochs = Epochs::default();
    let mut f = start::<true>(&mut epochs, Mode::Unattended);
    let mut skipped = start::<true>(&mut epochs, Mode::Sealed);
    skipped.empty_prefix([(); 9]).unwrap();
    assert!(f.grant(P, Right::Dock, 0, 10).is_err());
    for t in 1..=100_000 {
      f.empty(t).unwrap();
      finish(&mut f, 1);
      if t > 9 {
        skipped.empty(t).unwrap();
        finish(&mut skipped, 4);
      }
      if t >= 9 {
        assert_eq!((f.state, f.trace), (skipped.state, skipped.trace));
      }
    }
    assert!(f.state.help);
    assert_eq!(f.usage().peak, Counts([4, 2, 1, 0, 3]));
  }

  #[test]
  fn handoff_and_fresh_authorized_replay() {
    let mut epochs = Epochs::default();
    let mut live = start::<true>(&mut epochs, Mode::Participatory);
    let mut replay = start::<true>(&mut epochs, Mode::Participatory);
    let stale = live.grant(P, Right::Control, 1, 14).unwrap();
    let dock = live.grant(P, Right::Dock, 1, 14).unwrap();
    let mut recorded = None;
    for tick in 1..=14 {
      if tick == 11 {
        let token = live.grant(P, Right::Repair, 11, 12).unwrap();
        let req = Request { caller: P, grant: token, code: 1 };
        recorded = live.submit(tick, &[req]).unwrap().map(|a| (tick, a));
        assert_eq!(live.restore(&[], 0, &mut epochs), Err(Error::Turn(turn::Error::Busy)));
      } else {
        if tick == 13 {
          live.revoke(stale).unwrap();
          let fresh = live.grant(P, Right::Control, 13, 14).unwrap();
          for grant in [stale, dock] {
            let req = Request { caller: P, grant, code: 2 };
            assert_eq!(live.submit(tick, &[req]), Err(Error::Permission(participation::Error::Denied)));
          }
          live.revoke(fresh).unwrap();
        }
        live.empty(tick).unwrap();
      }
      if let Some((due, action)) = recorded
        && due == tick
      {
        let grant = replay.grant(P, Right::Repair, 11, 12).unwrap();
        assert_eq!(
          replay.submit(tick, &[Request { caller: P, grant, code: action as u8 }]),
          Ok(Some(action))
        );
      } else {
        replay.empty(tick).unwrap();
      }
      finish(&mut live, 1);
      finish(&mut replay, 4);
      assert_eq!((live.state, live.trace), (replay.state, replay.trace));
    }
    assert!(live.state.help);
    assert_eq!(live.usage().peak, Counts([4, 2, 1, 1, 3]));
    assert_eq!(live.observe(P, dock, Right::Dock), Err(Error::Permission(participation::Error::Denied)));
  }

  #[test]
  fn last_tick_is_not_the_first_tick_of_another_day() {
    let mut epochs = Epochs::default();
    let mut f = start::<false>(&mut epochs, Mode::Sealed);
    let mut bytes = [0; 64];
    f.save(&mut bytes).unwrap();
    bytes[24..32].copy_from_slice(&(u64::MAX - 1).to_le_bytes());
    bytes[58] = 1;
    f.restore(&bytes, 1, &mut epochs).unwrap();
    f.empty(u64::MAX).unwrap();
    finish(&mut f, 4);
    assert_eq!(f.empty(0), Err(Error::Turn(turn::Error::TimeExhausted)));
    assert_eq!(f.tick(), Ok(u64::MAX));
    let mut last = [0; 64];
    f.save(&mut last).unwrap();
    bytes[24..32].copy_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(bytes, last);
  }
}
