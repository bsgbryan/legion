// SPDX-License-Identifier: MIT OR Apache-2.0
//! Trusted host policy authorizes issuance. Tokens check the relationship,
//! not the identity of an untrusted caller or the honesty of the host.
use crate::{
  identity::{Epoch, WorldId},
  knowledge::{COLLAPSE, DELIVERY},
};
use core::num::NonZeroU64;

/// Host-authenticated participant name.
pub type Principal = NonZeroU64;
/// Launch policy, never inferred from camera or input availability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
  /// No external operations.
  Unattended,
  /// Read-only access under grants.
  Sealed,
  /// Explicit action and view grants.
  Participatory,
}
/// Each right fixes its target. One lease per channel in the Ferry proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Right {
  /// View public dock activity.
  Dock,
  /// Inspect the operator's account.
  Operator,
  /// Inspect fixture state and events in a trusted harness.
  Research,
  /// Repair crossing 1.
  Repair,
  /// Override operator 3's decision.
  Control,
}
/// Opaque, non-persistent handle to a particular permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grant {
  world: WorldId,
  epoch: Epoch,
  owner: Principal,
  serial: u64,
  right: Right,
  first: u64,
  end: u64,
}
/// Rejections disclose no agent state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
  /// No matching current permission.
  Denied,
  /// A live or reserved grant prevents replacement.
  Occupied,
  /// Start a fresh session rather than reusing a grant serial.
  Exhausted,
  /// Unknown command tag.
  InvalidCommand,
  /// Authorized but not at this boundary.
  NotApplicable,
}
/// Normalized action for a replay. This is not a bearer token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Action {
  /// Restore the crossing at 11.
  Repair = 1,
  /// Suppress any decision on the command tick, without delaying it.
  Hold = 2,
}
/// One submitted command with authenticated caller and current lease.
#[derive(Clone, Copy)]
pub struct Request {
  /// Host-authenticated caller.
  pub caller: Principal,
  /// Previously authorized right.
  pub grant: Grant,
  /// 1 repair, 2 hold. Other values are invalid.
  pub code: u8,
}
/// Session-local permissions. Only the trusted owner mutates these at boundaries.
pub struct Grants {
  world: WorldId,
  epoch: Epoch,
  mode: Mode,
  last: u64,
  slots: [Option<Grant>; 5],
}
impl Grants {
  /// Start with no rights, including after restore.
  pub fn new(world: WorldId, epoch: Epoch, mode: Mode) -> Self {
    Self { world, epoch, mode, last: 0, slots: [None; 5] }
  }
  /// Bind one right to `[first,end)`. The host must authorize this operation.
  /// Expired leases can be replaced, but never preempt a live controller.
  pub fn issue(
    &mut self,
    now: u64,
    owner: Principal,
    right: Right,
    first: u64,
    end: u64,
  ) -> Result<Grant, Error> {
    let action = matches!(right, Right::Control | Right::Repair);
    if self.mode == Mode::Unattended
      || (action && self.mode != Mode::Participatory)
      || first >= end
      || end <= now
    {
      return Err(Error::Denied);
    }
    let slot = &mut self.slots[right as usize];
    if slot.is_some_and(|old| old.end > now) {
      return Err(Error::Occupied);
    }
    self.last = self.last.checked_add(1).ok_or(Error::Exhausted)?;
    let grant = Grant { world: self.world, epoch: self.epoch, owner, serial: self.last, right, first, end };
    *slot = Some(grant);
    Ok(grant)
  }
  /// Release exactly this lease; stale revocation never evicts a replacement.
  pub fn revoke(&mut self, grant: Grant) -> Result<(), Error> {
    let slot = &mut self.slots[grant.right as usize];
    if *slot != Some(grant) {
      return Err(Error::Denied);
    }
    *slot = None;
    Ok(())
  }
  /// Check the target tick for actions and completed tick for views.
  pub fn check(&self, tick: u64, owner: Principal, grant: Grant, right: Right) -> Result<(), Error> {
    if self.slots[right as usize] != Some(grant)
      || grant.owner != owner
      || !(grant.first..grant.end).contains(&tick)
    {
      return Err(Error::Denied);
    }
    Ok(())
  }
  /// Normalize after authority, before latching. Only the action enters simulation.
  #[inline(never)]
  pub fn authorize_command(&self, tick: u64, request: Request) -> Result<Action, Error> {
    // F29/1 input slots are public even when no warning was sent. Checking
    // the operator's belief here would disclose it through command rejection.
    let (right, due, action) = match request.code {
      1 => (Right::Repair, COLLAPSE + 1, Action::Repair),
      2 => (Right::Control, DELIVERY + 1, Action::Hold),
      _ => return Err(Error::InvalidCommand),
    };
    self.check(tick, request.caller, request.grant, right)?;
    if tick != due {
      return Err(Error::NotApplicable);
    }
    Ok(action)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn revoke_expire_and_replace() {
    let p = Principal::MIN;
    let mut g = Grants::new(WorldId::MIN, Epoch::MIN, Mode::Participatory);
    let issue = |g: &mut Grants, now| g.issue(now, p, Right::Control, 10, 14);
    let a = issue(&mut g, 0).unwrap();
    assert_eq!(issue(&mut g, 0), Err(Error::Occupied));
    for t in [9, 14] {
      assert_eq!(g.check(t, p, a, Right::Control), Err(Error::Denied));
    }
    assert!(g.check(10, p, a, Right::Control).is_ok());
    let r = Request { caller: p, grant: a, code: 2 };
    assert_eq!(g.authorize_command(12, r), Err(Error::NotApplicable));
    assert_eq!(g.authorize_command(13, r), Ok(Action::Hold));
    assert_eq!(g.authorize_command(13, Request { code: 1, ..r }), Err(Error::Denied));
    assert_eq!(g.authorize_command(13, Request { code: 0, ..r }), Err(Error::InvalidCommand));
    assert_eq!(g.check(13, Principal::new(2).unwrap(), a, Right::Control), Err(Error::Denied));
    g.revoke(a).unwrap();
    for _ in 0..10_000 {
      let b = issue(&mut g, 10).unwrap();
      assert_eq!(g.revoke(a), Err(Error::Denied));
      g.revoke(b).unwrap();
    }
    issue(&mut g, 11).unwrap();
    g.issue(14, p, Right::Control, 14, 15).unwrap();
    g.last = u64::MAX;
    assert_eq!(g.issue(15, p, Right::Control, 15, 16), Err(Error::Exhausted));
    for mode in [Mode::Unattended, Mode::Sealed] {
      assert_eq!(issue(&mut Grants::new(WorldId::MIN, Epoch::MIN, mode), 0), Err(Error::Denied));
    }
  }
}
