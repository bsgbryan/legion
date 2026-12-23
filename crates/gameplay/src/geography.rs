// SPDX-License-Identifier: MIT OR Apache-2.0
//! River demonstration: one crossing is three directed edges, not a timer.
//!
//! Power from the dock to a release spot, drift to a landing, then return
//! under power to the dock. For example, a caller planning for Willow with
//! the old chart selects spot 4. If the current has changed by the drift
//! edge, the boat lands at Reeds instead. Planning never reads the river.
//!
//! For either current the graph has nine edges on places 0..=6. Places
//! 7..=15 have recognition bits but no routes. Each query inspects at most
//! three rows, allocates nothing and leaves position and timing to the caller.

/// Number of places represented by one light or recognition mask.
pub const PLACES: usize = 16;
/// Departure and return point for every crossing.
pub const DOCK: u8 = 0;
/// Landing downstream of spot 4 in the normal current.
pub const WILLOW: u8 = 1;
/// Landing downstream of spot 5 in the normal current.
pub const REACH: u8 = 2;
/// Landing downstream of spot 6 in the normal current.
pub const REEDS: u8 = 3;

/// World facts for a single observation or movement, not an observer's beliefs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Conditions {
  /// Whether the actual current has shifted from the normal chart.
  pub changed: bool,
  /// Safety reported by the world; route geometry does not decide when to sail.
  pub safe: bool,
  /// Bit `p` is set when the light at place `p` is on.
  pub lit: u16,
  /// Whether the observer can distinguish light from darkness at the queried place.
  pub visible: bool,
}

// Each row names a release spot and its [normal, changed] landings.
const ROUTES: [(u8, [u8; 2]); 3] =
  [(4, [WILLOW, REEDS]), (5, [REACH, WILLOW]), (6, [REEDS, REACH])];

/// Resolve the actual current at departure from a release spot.
/// Returns `None` at the dock, at landings and for every other non-release ID.
pub fn drift(from: u8, changed: bool) -> Option<u8> {
  for (spot, landings) in ROUTES {
    if spot == from {
      return Some(landings[usize::from(changed)]);
    }
  }
  None
}

/// Find the release spot for a landing using only the caller's believed current.
/// Returns `None` for non-landings. A stale belief can yield a valid but wrong spot.
pub fn release(destination: u8, known_changed: bool) -> Option<u8> {
  for (spot, landings) in ROUTES {
    if landings[usize::from(known_changed)] == destination {
      return Some(spot);
    }
  }
  None
}

/// One directed movement. Only the outbound edge lets the caller choose a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
  /// Travel under power from the dock to the specified release spot (4..=6).
  PowerTo(u8),
  /// Let the actual current carry the boat from a release spot to a landing.
  Drift,
  /// Travel under power from any landing to the dock.
  Return,
}

impl Edge {
  /// Resolve one edge from `from`, returning `None` for an invalid endpoint
  /// or departure. Only drift uses `changed`. The caller commits the returned
  /// place; rejection neither moves the boat nor consumes a turn here.
  pub fn traverse(self, from: u8, changed: bool) -> Option<u8> {
    match self {
      Self::PowerTo(spot @ 4..=6) if from == DOCK => Some(spot),
      Self::Drift => drift(from, changed),
      Self::Return if matches!(from, WILLOW | REACH | REEDS) => Some(DOCK),
      _ => None,
    }
  }
}

/// Return the single bit identifying a place, or `None` outside 0..=15.
/// A bit identifies a place; it does not establish that anyone has seen it.
pub fn recognition(place: u8) -> Option<u16> {
  1u16.checked_shl(u32::from(place))
}

/// Observe the light at a visible, valid place. `Some(false)` means observed
/// darkness; `None` means masked or invalid, never evidence of darkness.
pub fn sense(place: u8, conditions: Conditions) -> Option<bool> {
  if !conditions.visible {
    return None;
  }
  Some(conditions.lit & recognition(place)? != 0)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn both_charts_and_their_inverses_cover_exactly_three_routes() {
    for (changed, expected) in [(false, [1, 2, 3]), (true, [3, 1, 2])] {
      for (spot, landing) in (4..=6).zip(expected) {
        assert_eq!(drift(spot, changed), Some(landing));
        assert_eq!(release(landing, changed), Some(spot));
      }
      for place in 0..=u8::MAX {
        if !(4..=6).contains(&place) {
          assert_eq!(drift(place, changed), None);
        }
        if !(1..=3).contains(&place) {
          assert_eq!(release(place, changed), None);
        }
      }
    }
  }

  #[test]
  fn stale_chart_changes_the_landing_not_the_planned_departure() {
    let spot = release(WILLOW, false).unwrap();
    let start = Edge::PowerTo(spot).traverse(DOCK, false).unwrap();
    assert_eq!(start, 4);
    let landing = Edge::Drift.traverse(start, true).unwrap();
    assert_eq!(landing, REEDS);
    assert_eq!(Edge::Return.traverse(landing, true), Some(DOCK));
    assert_eq!(release(WILLOW, true), Some(5));
  }

  #[test]
  fn only_nine_edges_are_traversable_in_each_current() {
    for changed in [false, true] {
      let mut count = 0;
      for from in 0..=u8::MAX {
        for to in 0..=u8::MAX {
          let powered = Edge::PowerTo(to).traverse(from, changed);
          assert_eq!(powered, (from == 0 && (4..=6).contains(&to)).then_some(to));
          count += usize::from(powered.is_some());
        }
        let downstream = Edge::Drift.traverse(from, changed);
        let home = Edge::Return.traverse(from, changed);
        assert_eq!(downstream, drift(from, changed));
        assert_eq!(home, (1..=3).contains(&from).then_some(0));
        count += usize::from(downstream.is_some()) + usize::from(home.is_some());
      }
      assert_eq!(count, 9);
    }
  }

  #[test]
  fn every_light_mask_distinguishes_darkness_from_no_observation() {
    assert_eq!(PLACES, 16);
    for lit in 0..=u16::MAX {
      let conditions = Conditions { changed: true, safe: false, lit, visible: true };
      for place in 0..16 {
        let bit = 1u16 << place;
        assert_eq!(recognition(place), Some(bit));
        assert_eq!(sense(place, conditions), Some(lit & bit != 0));
        assert_eq!(sense(place, Conditions { visible: false, ..conditions }), None);
      }
    }
  }

  #[test]
  fn invalid_places_never_alias_a_visible_light() {
    let conditions = Conditions { changed: false, safe: true, lit: u16::MAX, visible: true };
    for place in 16..=u8::MAX {
      assert_eq!(recognition(place), None);
      assert_eq!(sense(place, conditions), None);
    }
    assert_eq!(sense(15, conditions), Some(true));
    assert_eq!(sense(DOCK, Conditions::default()), None);
  }
}
