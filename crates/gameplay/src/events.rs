// SPDX-License-Identifier: MIT OR Apache-2.0
//! A public trace is not a mailbox. Reading an event never delivers it.

/// Ordered one-byte tags in WORLD.md §11.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Event {
  /// The crossing failed.
  Collapse = 1,
  /// The witness saw it.
  Seen,
  /// Testimony entered transit.
  Sent,
  /// An authorized repair succeeded.
  Repaired,
  /// The operator received the report.
  Received,
  /// The operator requested assistance.
  Help,
  /// The controller suppressed this decision.
  Held,
}

/// Fixed trace in ordinal order. Replace on acceptance, never on a read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Events {
  items: [Event; 3],
  len: u8,
}
impl Default for Events {
  fn default() -> Self {
    Self { items: [Event::Collapse; 3], len: 0 }
  }
}
impl Events {
  /// Append after reservation. A false result is a violated internal bound.
  #[must_use]
  pub fn push(&mut self, event: Event) -> bool {
    let Some(slot) = self.items.get_mut(self.len as usize) else { return false };
    *slot = event;
    self.len += 1;
    true
  }
  /// Pair slice index with completed tick and world for event identity.
  pub fn ordered(&self) -> &[Event] {
    &self.items[..self.len as usize]
  }
}

/// One durable delivery reservation, independent of observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mail<T>(Option<(u64, T)>);
impl<T> Default for Mail<T> {
  fn default() -> Self {
    Self(None)
  }
}
impl<T> Mail<T> {
  /// Reserve before emitting a send event. Return unaccepted content intact.
  pub fn send(&mut self, now: u64, due: u64, item: T) -> Result<(), T> {
    if due <= now || self.0.is_some() {
      return Err(item);
    }
    self.0 = Some((due, item));
    Ok(())
  }
  /// Inspect the deadline without acknowledging the message.
  pub fn due(&self) -> Option<u64> {
    self.0.as_ref().map(|v| v.0)
  }
  /// Transfer to the recipient only at the appointed boundary.
  pub fn deliver(&mut self, tick: u64) -> Option<T> {
    if self.due() != Some(tick) {
      return None;
    }
    self.0.take().map(|v| v.1)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn neither_a_full_trace_nor_a_read_displaces_a_report() {
    let mut mail = Mail::default();
    for n in 0..10_000 {
      assert_eq!(mail.send(n, n, 42), Err(42));
      mail.send(n, n + 1, n).unwrap();
      assert_eq!(mail.send(n, n + 2, 99), Err(99));
      let mut trace = Events::default();
      let tags = [Event::Collapse, Event::Seen, Event::Sent];
      for tag in tags {
        assert!(trace.push(tag));
      }
      assert!(!trace.push(Event::Help));
      assert_eq!(trace.ordered(), tags);
      assert_eq!(mail.deliver(n), None);
      assert_eq!(mail.deliver(n + 1), Some(n));
      assert_eq!(mail.deliver(n + 1), None);
    }
  }
}
