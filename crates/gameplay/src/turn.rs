// SPDX-License-Identifier: MIT OR Apache-2.0
//! Four bounded phases per Ferry tick. Publication is not rollback.
use crate::time::after;
use core::task::Poll;

/// First failing lifecycle check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
  /// Private mutation failed. Discard this execution.
  Faulted,
  /// Finish the latched batch first.
  Busy,
  /// No accepted input to resume.
  Idle,
  /// Supply at least one unit.
  ZeroBudget,
  /// No next tick exists.
  TimeExhausted,
  /// Submit exactly the next tick.
  WrongTick,
}

/// One work unit, in canonical order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
  /// Apply the accepted intervention.
  Input,
  /// Perception and optional report.
  Sense,
  /// Deliver prior reports.
  Deliver,
  /// Decide and publish.
  Decide,
}
const ORDER: [Phase; 4] = [Phase::Input, Phase::Sense, Phase::Deliver, Phase::Decide];

enum Step<I> {
  Ready,
  Pending(I, usize),
  Faulted,
}

/// Single-owner execution cursor. Keep working storage private behind
/// `completed`; the phase callback must not block, panic or expose it.
pub struct Turn<I> {
  tick: u64,
  step: Step<I>,
}
impl<I: Copy> Turn<I> {
  /// Begin at a validated completed boundary.
  pub fn new(tick: u64) -> Self {
    Self { tick, step: Step::Ready }
  }
  /// Gate reads, checkpoint operations and permission changes.
  pub fn completed(&self) -> Result<u64, Error> {
    match self.step {
      Step::Ready => Ok(self.tick),
      Step::Pending(..) => Err(Error::Busy),
      Step::Faulted => Err(Error::Faulted),
    }
  }
  /// Check time before validating batch contents, without latching anything.
  pub fn check(&self, tick: u64) -> Result<(), Error> {
    let next = after(self.completed()?, 1).map_err(|_| Error::TimeExhausted)?;
    if tick != next {
      return Err(Error::WrongTick);
    }
    Ok(())
  }
  /// Latch a copy of an already validated batch. Never replace pending input.
  pub fn submit(&mut self, tick: u64, input: I) -> Result<(), Error> {
    self.check(tick)?;
    self.step = Step::Pending(input, 0);
    Ok(())
  }
  /// Run at most four phases. False signals an invariant failure; only a new
  /// session can recover. Resume pending work without a second submission.
  pub fn resume(
    &mut self,
    budget: u32,
    mut run: impl FnMut(u64, I, Phase) -> bool,
  ) -> Result<Poll<u64>, Error> {
    let (input, start) = match self.step {
      Step::Ready => return Err(Error::Idle),
      Step::Faulted => return Err(Error::Faulted),
      Step::Pending(i, p) => (i, p),
    };
    if budget == 0 {
      return Err(Error::ZeroBudget);
    }
    let end = (start + budget.min(4) as usize).min(4);
    // Fail closed even if a hosted test unwinds from the callback.
    self.step = Step::Faulted;
    for &phase in &ORDER[start..end] {
      if !run(self.tick + 1, input, phase) {
        return Err(Error::Faulted);
      }
    }
    if end < 4 {
      self.step = Step::Pending(input, end);
      return Ok(Poll::Pending);
    }
    self.tick += 1;
    self.step = Step::Ready;
    Ok(Poll::Ready(self.tick))
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn pending_never_replays_a_phase() {
    for budget in [1, 2, 3, 4, u32::MAX] {
      let mut t = Turn::new(0);
      assert_eq!(t.resume(0, |_, _, _| false), Err(Error::Idle));
      assert_eq!(t.submit(2, 4), Err(Error::WrongTick));
      t.submit(1, 9).unwrap();
      let mut count = 0;
      loop {
        assert_eq!(t.submit(1, 5), Err(Error::Busy));
        assert_eq!(t.resume(0, |_, _, _| false), Err(Error::ZeroBudget));
        let progress = t
          .resume(budget, |tick, input, p| {
            assert_eq!((tick, input, p), (1, 9, ORDER[count]));
            count += 1;
            true
          })
          .unwrap();
        if progress.is_ready() {
          break;
        }
        assert_eq!(t.completed(), Err(Error::Busy));
      }
      assert_eq!((count, t.completed()), (4, Ok(1)));
    }
    assert_eq!(Turn::new(u64::MAX).submit(0, ()), Err(Error::TimeExhausted));
  }
  #[test]
  fn fault_after_private_write_never_publishes() {
    let mut t = Turn::new(1);
    t.submit(2, ()).unwrap();
    let mut writes = 0;
    assert_eq!(
      t.resume(4, |_, _, _| {
        writes += 1;
        writes < 2
      }),
      Err(Error::Faulted)
    );
    assert_eq!(writes, 2);
    assert_eq!(t.completed(), Err(Error::Faulted));
    assert_eq!(t.submit(2, ()), Err(Error::Faulted));
    assert_eq!(t.resume(1, |_, _, _| true), Err(Error::Faulted));
  }
}
