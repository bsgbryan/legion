// SPDX-License-Identifier: MIT OR Apache-2.0
//! Checked, allocation-free village transitions and headless world primitives. A failed village transition returns
//! `false` without writes. Flags use 0/1. `capacity` confirms that the caller
//! has reserved all required output slots for the duration of the call.
#![no_std]
#![forbid(unsafe_code)]

pub mod capacity;
pub mod checkpoint;
pub mod events;
pub mod ferry;
pub mod geography;
pub mod identity;
pub mod knowledge;
pub mod observation;
pub mod participation;
pub mod river;
pub mod time;
pub mod turn;

// Exclusive destinations stay borrowed until commit or abandonment. This
// guards local writes, not the caller's queue or concurrent readers.
#[must_use]
struct Reserved<'a, const N: usize>([(&'a mut u32, u32); N]);

impl<'a, const N: usize> Reserved<'a, N> {
  fn prepare(capacity: bool, writes: [(&'a mut u32, u32); N]) -> Option<Self> {
    capacity.then_some(Self(writes))
  }

  fn commit(self) {
    for (slot, value) in self.0 {
      *slot = value;
    }
  }
}

/// Consume one present, unsaved crystal and raise maximum health by 1..=100.
/// Reject missing capacity, invalid state or amount, and health overflow.
#[inline(never)]
pub fn collect(
  maximum: &mut u32, present: &mut u32, saved: &mut u32, amount: u32, capacity: bool,
) -> bool {
  if *present != 1 || *saved != 0 || !(1..=100).contains(&amount) {
    return false;
  }
  let Some(next) = maximum.checked_add(amount) else { return false };
  let Some(grant) = Reserved::prepare(capacity, [
    (maximum, next), (present, 0), (saved, 1),
  ]) else { return false };
  grant.commit();
  true
}

/// Spend one key only for a locked door with capacity. Does not move the player.
#[inline(never)]
pub fn unlock(keys: &mut u32, locked: &mut u32, capacity: bool) -> bool {
  if *locked != 1 {
    return false;
  }
  let Some(next) = keys.checked_sub(1) else { return false };
  let Some(entry) = Reserved::prepare(capacity, [(keys, next), (locked, 0)]) else {
    return false;
  };
  entry.commit();
  true
}

/// Clear a nonzero deadline at or after expiry, before drinks on this tick.
/// Return false if inactive or not yet due.
#[inline(never)]
pub fn expire(until: &mut u32, tick: u32) -> bool {
  if *until == 0 || tick < *until {
    return false;
  }
  *until = 0;
  true
}

/// Replace (never stack) haste from this tick. Reject durations outside
/// 1..=500 and deadlines that would wrap the tick counter.
#[inline(never)]
pub fn drink(until: &mut u32, tick: u32, duration: u32) -> bool {
  if !(1..=500).contains(&duration) {
    return false;
  }
  let Some(next) = tick.checked_add(duration) else { return false };
  *until = next;
  true
}

/// Pay one coin for ten durability, capped at 100. Reject a closed shop,
/// missing capacity, undamaged or invalid gear, insufficient gold or a full till.
#[inline(never)]
pub fn repair(
  gold: &mut u32, till: &mut u32, durability: &mut u32, open: bool, capacity: bool,
) -> bool {
  if !open || *durability >= 100 {
    return false;
  }
  let Some(balance) = gold.checked_sub(1) else { return false };
  let Some(receipts) = till.checked_add(1) else { return false };
  let restored = (*durability + 10).min(100);
  let Some(trade) = Reserved::prepare(capacity, [
    (gold, balance), (till, receipts), (durability, restored),
  ]) else { return false };
  trade.commit();
  true
}

/// Add a rounded-down quarter before the exclusive deadline, or return
/// `None` on overflow. Zero and expired deadlines give unmodified speed.
#[inline(never)]
pub fn speed(base: u32, until: u32, tick: u32) -> Option<u32> {
  if tick < until { base.checked_add(base / 4) } else { Some(base) }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn abandoned_preparation_has_no_effect() {
    let (mut a, mut b) = (1, 2);
    {
      let _pending = Reserved::prepare(true, [(&mut a, 0), (&mut b, 3)]).unwrap();
    }
    assert_eq!((a, b), (1, 2));
  }

  #[test]
  fn sustained_exhaustion_and_retry() {
    const ROUNDS: u32 = 100_000;
    let (mut hp, mut keys, mut gold, mut till) = (0, ROUNDS, ROUNDS, 0);
    for i in 0..ROUNDS {
      let (mut present, mut saved, mut locked, mut gear) = (1, 0, 1, i % 100);
      for capacity in [false, false, true] {
        assert_eq!(collect(&mut hp, &mut present, &mut saved, 1, capacity), capacity);
        assert_eq!(unlock(&mut keys, &mut locked, capacity), capacity);
        assert_eq!(repair(&mut gold, &mut till, &mut gear, true, capacity), capacity);
        let done = i + u32::from(capacity);
        assert_eq!((hp, keys, gold, till), (done, ROUNDS - done, ROUNDS - done, done));
        let expected = if capacity { (0, 1, 0, (i % 100 + 10).min(100)) } else { (1, 0, 1, i % 100) };
        assert_eq!((present, saved, locked, gear), expected);
      }
    }
  }

  #[test]
  fn crystal_is_exact_and_persistent() {
    let (mut hp, mut present, mut saved) = (u32::MAX - 100, 1, 0);
    for (amount, capacity) in [(0, true), (101, true), (1, false)] {
      assert!(!collect(&mut hp, &mut present, &mut saved, amount, capacity));
      assert_eq!((hp, present, saved), (u32::MAX - 100, 1, 0));
    }
    assert!(collect(&mut hp, &mut present, &mut saved, 100, true));
    assert_eq!((hp, present, saved), (u32::MAX, 0, 1));
    for (health, visible, recorded) in [(0, 0, 0), (0, 1, 1), (0, 2, 0), (u32::MAX, 1, 0)] {
      (hp, present, saved) = (health, visible, recorded);
      assert!(!collect(&mut hp, &mut present, &mut saved, 1, true));
      assert_eq!((hp, present, saved), (health, visible, recorded));
    }
  }

  #[test]
  fn door_spends_once() {
    let (mut keys, mut locked) = (0, 1);
    assert!(!unlock(&mut keys, &mut locked, true));
    assert_eq!((keys, locked), (0, 1));
    keys = 2;
    assert!(!unlock(&mut keys, &mut locked, false));
    assert_eq!((keys, locked), (2, 1));
    assert!(unlock(&mut keys, &mut locked, true));
    assert!(!unlock(&mut keys, &mut locked, true));
    assert_eq!((keys, locked), (1, 0));
  }

  #[test]
  fn expiry_precedes_refresh() {
    let mut until = 0;
    assert!(!expire(&mut until, 0));
    assert_eq!(speed(u32::MAX, until, 0), Some(u32::MAX));
    assert!(drink(&mut until, 1, 4));
    assert!(drink(&mut until, 3, 4));
    assert_eq!(until, 7);
    assert!(!expire(&mut until, 6));
    assert_eq!(speed(11, until, 6), Some(13));
    assert_eq!(speed(u32::MAX, until, 6), None);
    assert_eq!(speed(11, until, 7), Some(11));
    assert!(expire(&mut until, 7));
    assert_eq!(until, 0);
    assert!(drink(&mut until, 7, 500));
    for (tick, duration) in [(8, 0), (8, 501), (u32::MAX, 1)] {
      assert!(!drink(&mut until, tick, duration));
      assert_eq!(until, 507);
    }
    assert!(expire(&mut until, 508));
    assert!(drink(&mut until, u32::MAX - 1, 1));
    assert_eq!(until, u32::MAX);
  }

  #[test]
  fn trade_preserves_coins_and_caps_repairs() {
    for (coins, shop, gear, open, capacity) in [
      (0, 0, 10, true, true), (1, u32::MAX, 10, true, true),
      (1, 0, 100, true, true), (1, 0, u32::MAX, true, true),
      (1, 0, 10, false, true), (1, 0, 10, true, false),
    ] {
      let (mut gold, mut till, mut durability) = (coins, shop, gear);
      assert!(!repair(&mut gold, &mut till, &mut durability, open, capacity));
      assert_eq!((gold, till, durability), (coins, shop, gear));
    }
    let (mut gold, mut till, mut gear) = (2, 3, 89);
    assert!(repair(&mut gold, &mut till, &mut gear, true, true));
    assert_eq!((gold, till, gear), (1, 4, 99));
    assert!(repair(&mut gold, &mut till, &mut gear, true, true));
    assert_eq!((gold, till, gear), (0, 5, 100));
  }
}
