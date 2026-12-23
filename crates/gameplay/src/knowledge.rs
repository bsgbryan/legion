// SPDX-License-Identifier: MIT OR Apache-2.0
//! What each resident knows. Neither receipt nor a decision reads the bridge.
use crate::events::Mail;

// F29/1 schedules a world event, never an answer. Keep the scenario's
// public intervention windows independent of whether a report was sent.
pub(crate) const COLLAPSE: u64 = 10;
const TRANSIT: u64 = 2;
pub(crate) const DELIVERY: u64 = COLLAPSE + TRANSIT;

/// The fact asserted, not necessarily the current condition.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(u8)]
pub enum Condition {
  /// The crossing can be used.
  #[default]
  Open,
  /// The crossing has failed.
  Impassable,
}
/// Evidence retained after delivery. Actor IDs are local to this island.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Source {
  /// The agent's own observation.
  #[default]
  Direct,
  /// Testimony from witness 2 about the collapse at 10.
  Witness,
}
/// One bounded memory, replaced only on evidence defined by the fixture.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Belief {
  /// Asserted condition.
  pub condition: Condition,
  /// How the agent knows.
  pub source: Source,
  /// When the evidence originated.
  pub observed: u64,
  /// When it reached this agent.
  pub learned: u64,
}
/// A closed, typed assertion: witness 2 saw crossing 1 fail at 10, for operator 3.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Warning;

/// Fixed Ferry roles. The initial direct accounts agree at tick zero.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Knowledge {
  /// Witness's latest firsthand knowledge.
  pub witness: Belief,
  /// Operator's latest account.
  pub operator: Belief,
  /// Testimony not yet received.
  pub report: Mail<Warning>,
}
impl Knowledge {
  /// Record the scheduled perception, even when reporting is omitted.
  pub fn witness_collapse(&mut self) {
    self.witness =
      Belief { condition: Condition::Impassable, source: Source::Direct, observed: COLLAPSE, learned: COLLAPSE };
  }
  /// Reserve the only delivery slot after perception at 10.
  #[inline(never)]
  #[must_use]
  pub fn send_warning(&mut self) -> bool {
    let now = self.witness.learned;
    self.witness.condition == Condition::Impassable
      && now.checked_add(TRANSIT).is_some_and(|due| self.report.send(now, due, Warning).is_ok())
  }
  /// Deliver once. The original observation time survives the trip.
  pub fn receive(&mut self, tick: u64) -> bool {
    let Some(Warning) = self.report.deliver(tick) else { return false };
    self.operator =
      Belief { condition: Condition::Impassable, source: Source::Witness, observed: COLLAPSE, learned: tick };
    true
  }
  /// Only the tick after learning from the witness offers a choice. A hold
  /// suppresses it; neither a later tick nor clock wrap offers another.
  pub fn requests_help(&self, tick: u64, held: bool) -> bool {
    !held
      && self.operator.source == Source::Witness
      && self.operator.condition == Condition::Impassable
      && self.operator.learned.checked_add(1) == Some(tick)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn only_testimony_opens_a_decision_and_time_never_wraps() {
    let mut k = Knowledge::default();
    k.witness_collapse();
    k.operator = k.witness;
    assert!(!k.requests_help(11, false));
    k.report.send(10, u64::MAX, Warning).unwrap();
    assert!(k.receive(u64::MAX));
    assert!(!k.requests_help(u64::MAX, false));
    assert!(!k.requests_help(0, false));
  }
  #[test]
  fn absence_of_evidence_and_old_news() {
    let mut k = Knowledge::default();
    assert!(!k.send_warning());
    k.witness_collapse();
    assert!(!k.requests_help(13, false));
    assert!(k.send_warning());
    assert!(!k.send_warning());
    assert!(!k.receive(11));
    assert_eq!(k.operator, Belief::default());
    assert!(k.receive(12));
    assert!(!k.receive(12));
    assert_eq!((k.operator.observed, k.operator.learned, k.operator.source), (10, 12, Source::Witness));
    assert!(k.requests_help(13, false));
    assert!(!k.requests_help(13, true));
    assert!(!k.requests_help(14, false));
  }
}
