// SPDX-License-Identifier: MIT OR Apache-2.0
//! Integer logical time. The owner decides when to spend work, never how
//! much simulated time passes inside a turn.

/// Invalid clock, deadline or scheduling request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
  /// Seconds per tick must be a reduced positive fraction.
  Rate,
  /// A result would wrap.
  Exhausted,
  /// Delayed work must target a future tick.
  NotFuture,
  /// No room for another deadline.
  Full,
}

/// Exact seconds per tick.
#[derive(Debug, Eq, PartialEq)]
pub struct Rate(u32, u32);
impl Rate {
  /// Source v1 at r ticks per second maps to `new(1, r)`.
  pub fn new(seconds: u32, ticks: u32) -> Result<Self, Error> {
    let (mut a, mut b) = (seconds, ticks);
    while b != 0 {
      (a, b) = (b, a % b);
    }
    if seconds == 0 || ticks == 0 || a != 1 {
      return Err(Error::Rate);
    }
    Ok(Self(seconds, ticks))
  }
  /// Return whole seconds and remaining numerator in units of 1/denominator.
  pub fn elapsed(&self, tick: u64) -> Result<(u64, u32), Error> {
    let n = u128::from(tick) * u128::from(self.0);
    let d = u128::from(self.1);
    Ok(((n / d).try_into().map_err(|_| Error::Exhausted)?, (n % d) as u32))
  }
}

/// Reject a zero delay or unrepresentable deadline.
pub fn after(now: u64, delay: u64) -> Result<u64, Error> {
  if delay == 0 {
    return Err(Error::NotFuture);
  }
  now.checked_add(delay).ok_or(Error::Exhausted)
}

/// Canonical scheduling key. Issuer zero is reserved for world rules.
#[derive(Clone, Copy, Debug, PartialOrd, Ord, PartialEq, Eq)]
pub struct Due {
  /// Absolute tick.
  pub tick: u64,
  /// Rule phase rank.
  pub phase: u8,
  /// Persistent serial or zero.
  pub issuer: u64,
  /// Queue-wide sequence, also strictly increasing within each issuer.
  pub ordinal: u64,
}

/// Fixed deadline set for a single owner. Preserve both entries and sequence
/// when checkpointing dynamic schedules. Ferry's fixed dates need no queue.
pub struct Schedule<const N: usize> {
  entries: [Option<Due>; N],
  last: u64,
}
impl<const N: usize> Default for Schedule<N> {
  fn default() -> Self {
    Self { entries: [None; N], last: 0 }
  }
}
impl<const N: usize> Schedule<N> {
  /// Submit in canonical rule order, never worker completion order. O(N).
  pub fn insert(&mut self, now: u64, delay: u64, phase: u8, issuer: u64) -> Result<Due, Error> {
    let tick = after(now, delay)?;
    let ordinal = self.last.checked_add(1).ok_or(Error::Exhausted)?;
    let slot = self.entries.iter_mut().find(|v| v.is_none()).ok_or(Error::Full)?;
    let entry = Due { tick, phase, issuer, ordinal };
    *slot = Some(entry);
    self.last = ordinal;
    Ok(entry)
  }
  /// Take only the earliest eligible item, scanning at most N entries.
  pub fn pop(&mut self, now: u64) -> Option<Due> {
    self.entries.iter_mut().filter(|v| v.is_some_and(|d| d.tick <= now)).min()?.take()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn exact_time() {
    for (n, d) in [(0, 1), (1, 0), (0, 0), (6, 4)] {
      assert_eq!(Rate::new(n, d), Err(Error::Rate));
    }
    assert_eq!(Rate::new(2, 3).unwrap().elapsed(7), Ok((4, 2)));
    assert_eq!(Rate::new(2, 1).unwrap().elapsed(u64::MAX), Err(Error::Exhausted));
    assert_eq!(after(u64::MAX - 1, 1), Ok(u64::MAX));
    assert_eq!(after(u64::MAX, 1), Err(Error::Exhausted));
    assert_eq!(after(0, 0), Err(Error::NotFuture));
  }
  #[test]
  fn ties_and_reuse() {
    let mut q = Schedule::<4>::default();
    let last = q.insert(0, 2, 0, 0).unwrap();
    let third = q.insert(0, 1, 2, 0).unwrap();
    let second = q.insert(0, 1, 1, 3).unwrap();
    let first = q.insert(0, 1, 1, 2).unwrap();
    assert_eq!(q.insert(0, 1, 1, 2), Err(Error::Full));
    assert_eq!(q.pop(0), None);
    assert_eq!(q.pop(1), Some(first));
    let tied = q.insert(0, 1, 1, 3).unwrap();
    assert_eq!(tied.ordinal, 5);
    for key in [second, tied, third, last] {
      assert_eq!(q.pop(2), Some(key));
    }
    q.last = u64::MAX;
    assert_eq!(q.insert(1, 1, 0, 0), Err(Error::Exhausted));
  }
}
