// SPDX-License-Identifier: MIT OR Apache-2.0
//! Durable names and ephemeral handles for a single trusted host. The host
//! must keep one registry and one incarnation issuer across session changes.
use core::num::{NonZeroU64, NonZeroU128};

/// Nonzero world namespace. Encode as big-endian bytes in display order.
pub type WorldId = NonZeroU128;
/// Unique execution epoch; never restored from a checkpoint.
pub type Epoch = NonZeroU64;

/// Identity failures never consume a serial or modify a slot.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
  /// Already registered in this host.
  Duplicate,
  /// No free slot.
  Full,
  /// No further identities are representable.
  Exhausted,
  /// Wrong namespace.
  Foreign,
  /// Never allocated here.
  Unknown,
  /// A historical reference with no live object.
  Retired,
  /// Wrong session or expired slot.
  Stale,
}

/// Fixed namespace registry. Retain registrations across session replacement.
pub struct Registry<const N: usize>([Option<WorldId>; N]);
impl<const N: usize> Default for Registry<N> {
  fn default() -> Self {
    Self([None; N])
  }
}
impl<const N: usize> Registry<N> {
  /// Register a new world once. A restore reuses its existing registration.
  pub fn register(&mut self, id: WorldId) -> Result<(), Error> {
    if self.0.contains(&Some(id)) {
      return Err(Error::Duplicate);
    }
    *self.0.iter_mut().find(|s| s.is_none()).ok_or(Error::Full)? = Some(id);
    Ok(())
  }
}

/// Host-owned nonrecycling session issuer. Never reset while tokens survive.
#[derive(Default)]
pub struct Epochs(u64);
impl Epochs {
  /// Issue a fresh incarnation or refuse further sessions.
  pub fn issue(&mut self) -> Result<Epoch, Error> {
    self.0 = self.0.checked_add(1).ok_or(Error::Exhausted)?;
    Ok(Epoch::new(self.0).unwrap())
  }
}

/// Historical identity; existence does not imply liveness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Object {
  /// Owning world.
  pub world: WorldId,
  /// Committed creation number.
  pub serial: NonZeroU64,
}

/// Capability for lookup within one live execution, never a save value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle {
  world: WorldId,
  epoch: Epoch,
  slot: usize,
  generation: u64,
}

#[derive(Clone, Copy, Default)]
struct Slot {
  generation: u64,
  serial: Option<NonZeroU64>,
}

/// Fixed-capacity live set. Lookups by durable name scan at most N slots.
pub struct Objects<const N: usize> {
  world: WorldId,
  epoch: Epoch,
  last: u64,
  slots: [Slot; N],
}
impl<const N: usize> Objects<N> {
  /// Start a newly registered world (not a general checkpoint decoder).
  pub fn new(world: WorldId, epoch: Epoch) -> Self {
    Self { world, epoch, last: 0, slots: [Slot::default(); N] }
  }
  /// Last committed serial, including retired objects.
  pub fn high_water(&self) -> u64 {
    self.last
  }
  /// Reserve a reusable slot before committing the next persistent identity.
  pub fn create(&mut self) -> Result<(Object, Handle), Error> {
    let next = self.last.checked_add(1).ok_or(Error::Exhausted)?;
    let slot =
      self.slots.iter().position(|s| s.serial.is_none() && s.generation < u64::MAX).ok_or(Error::Full)?;
    let serial = NonZeroU64::new(next).unwrap();
    self.slots[slot].generation += 1;
    self.slots[slot].serial = Some(serial);
    self.last = next;
    Ok((Object { world: self.world, serial }, self.handle(slot)))
  }
  fn handle(&self, slot: usize) -> Handle {
    Handle { world: self.world, epoch: self.epoch, slot, generation: self.slots[slot].generation }
  }
  /// Resolve a persistent reference without consulting another world's slots.
  pub fn lookup(&self, object: Object) -> Result<Handle, Error> {
    if object.world != self.world {
      return Err(Error::Foreign);
    }
    if object.serial.get() > self.last {
      return Err(Error::Unknown);
    }
    self
      .slots
      .iter()
      .position(|s| s.serial == Some(object.serial))
      .map(|i| self.handle(i))
      .ok_or(Error::Retired)
  }
  /// Check incarnation and generation before accessing a live object.
  pub fn resolve(&self, handle: Handle) -> Result<Object, Error> {
    let slot = self.slots.get(handle.slot).ok_or(Error::Stale)?;
    if self.handle(handle.slot) != handle {
      return Err(Error::Stale);
    }
    Ok(Object { world: self.world, serial: slot.serial.ok_or(Error::Stale)? })
  }
  /// Release live storage only. Historical names never change meaning.
  pub fn retire(&mut self, handle: Handle) -> Result<(), Error> {
    self.resolve(handle)?;
    self.slots[handle.slot].serial = None;
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn identity_survives_churn_not_handle_reuse() {
    let a = WorldId::MIN;
    let b = WorldId::new(2).unwrap();
    let mut registry = Registry::<1>::default();
    registry.register(a).unwrap();
    assert_eq!(registry.register(a), Err(Error::Duplicate));
    assert_eq!(registry.register(b), Err(Error::Full));
    let mut epochs = Epochs::default();
    let mut set = Objects::<1>::new(a, epochs.issue().unwrap());
    let mut other = Objects::<1>::new(a, epochs.issue().unwrap());
    let (_, foreign) = other.create().unwrap();
    let mut previous = None;
    for i in 1..=100_000 {
      let (id, h) = set.create().unwrap();
      if let Some(old) = previous {
        assert_eq!(set.resolve(old), Err(Error::Stale));
      }
      previous = Some(h);
      assert_eq!(id.serial.get(), i);
      assert_eq!(set.lookup(id), Ok(h));
      assert_eq!(set.lookup(Object { world: b, ..id }), Err(Error::Foreign));
      assert_eq!(set.resolve(foreign), Err(Error::Stale));
      assert_eq!(set.create(), Err(Error::Full));
      assert_eq!(set.high_water(), i);
      set.retire(h).unwrap();
      assert_eq!(set.lookup(id), Err(Error::Retired));
      assert_eq!(set.retire(h), Err(Error::Stale));
    }
    set.slots[0].generation = u64::MAX;
    assert_eq!(set.create(), Err(Error::Full));
    other.last = u64::MAX;
    assert_eq!(other.create(), Err(Error::Exhausted));
    assert_eq!(Epochs(u64::MAX).issue(), Err(Error::Exhausted));
  }
}
