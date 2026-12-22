// SPDX-License-Identifier: MIT OR Apache-2.0
//! Value-only projections. A camera cannot enumerate private events.
use crate::knowledge::{Belief, Condition, Source};
use crate::participation::{Error, Grant, Grants, Principal, Right};

/// Public activity, not a view of the crossing itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dock {
  /// Last completed tick.
  pub tick: u64,
  /// Whether a request has been made.
  pub help: bool,
}
/// Explicit fields rather than a reference to a growing private memory type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Account {
  /// The same activity visible at the dock.
  pub dock: Dock,
  /// What the operator thinks, never a route query.
  pub condition: Condition,
  /// Evidence category.
  pub source: Source,
  /// When this account was acquired.
  pub learned: u64,
}
/// Copy only the requested view at a checked completed boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
  /// No private testimony.
  Public(Dock),
  /// Includes the operator's account.
  Personal(Account),
}

impl Dock {
  /// Trusted owner supplies the completed values. No automatic fallback or
  /// promotion, even for research access (a separate test-only operation).
  #[inline(never)]
  pub fn project_view(
    self,
    grants: &Grants,
    caller: Principal,
    token: Grant,
    requested: Right,
    belief: Belief,
  ) -> Result<View, Error> {
    grants.check(self.tick, caller, token, requested)?;
    match requested {
      Right::Dock => Ok(View::Public(self)),
      Right::Operator => Ok(View::Personal(Account {
        dock: self,
        condition: belief.condition,
        source: belief.source,
        learned: belief.learned,
      })),
      _ => Err(Error::Denied),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{
    identity::{Epoch, WorldId},
    participation::Mode,
  };
  #[test]
  fn dock_does_not_disclose_a_warning() {
    let owner = Principal::MIN;
    let mut g = Grants::new(WorldId::MIN, Epoch::MIN, Mode::Sealed);
    let token = g.issue(0, owner, Right::Dock, 0, 13).unwrap();
    let dock = Dock { tick: 12, help: false };
    for condition in [Condition::Open, Condition::Impassable] {
      let b = Belief { condition, ..Belief::default() };
      assert_eq!(dock.project_view(&g, owner, token, Right::Dock, b), Ok(View::Public(dock)));
      assert_eq!(dock.project_view(&g, owner, token, Right::Operator, b), Err(Error::Denied));
    }
    g.revoke(token).unwrap();
    assert_eq!(dock.project_view(&g, owner, token, Right::Dock, Belief::default()), Err(Error::Denied));
  }
}
