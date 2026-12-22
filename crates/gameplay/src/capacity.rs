// SPDX-License-Identifier: MIT OR Apache-2.0
//! Ferry logical reservations. These are not estimates of compiled layout.
use crate::participation::Mode;

/// Resources in launch diagnostic order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Resource {
  /// Permanent roles.
  Objects,
  /// Resident accounts.
  Beliefs,
  /// Messages awaiting delivery.
  Reports,
  /// Accepted commands in the current batch.
  Commands,
  /// Trace entries for one tick.
  Events,
  /// Caller-provided output bytes.
  Destination,
  /// Independent restore candidates.
  Staging,
}
use Resource::*;
/// First unmet reservation; no prefix is accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capacity {
  /// Which limit failed.
  pub resource: Resource,
  /// Minimum units (bytes for destination).
  pub required: usize,
  /// Available units.
  pub supplied: usize,
}
impl Resource {
  /// Check a reservation before touching storage.
  pub fn check(self, required: usize, supplied: usize) -> Result<(), Capacity> {
    if required > supplied { Err(Capacity { resource: self, required, supplied }) } else { Ok(()) }
  }
}
/// Per-session counts indexed by the first five resource discriminants.
/// Destination and staging are separate caller/operation resources.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts(pub [usize; 5]);
impl Counts {
  /// Logical storage selected by this session. Extra host capacity is not claimed.
  pub fn required(report: bool, mode: Mode) -> Self {
    Self([4, 2, report as usize, (mode == Mode::Participatory) as usize, 2 + report as usize])
  }
  /// Check all reservations in stable order before accepting the session.
  pub fn reserve(self, offered: Self) -> Result<Usage, Capacity> {
    for (i, resource) in [Objects, Beliefs, Reports, Commands, Events].into_iter().enumerate() {
      resource.check(self.0[i], offered.0[i])?;
    }
    Ok(Usage { required: self, reserved: self, current: Self::default(), peak: Self::default() })
  }
}
/// Owner-only telemetry, not an input to decisions or resident observations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
  /// Minimum counts.
  pub required: Counts,
  /// Actual logical reservation.
  pub reserved: Counts,
  /// Latest counts.
  pub current: Counts,
  /// High water by resource since launch or restore.
  pub peak: Counts,
}
impl Usage {
  /// Sample at acceptance, each phase and publication.
  pub fn record(&mut self, counts: Counts) {
    self.current = counts;
    for (peak, n) in self.peak.0.iter_mut().zip(counts.0) {
      *peak = (*peak).max(n);
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn every_limit_and_recovery() {
    for report in [false, true] {
      for mode in [Mode::Sealed, Mode::Unattended, Mode::Participatory] {
        let required = Counts::required(report, mode);
        for (i, resource) in [Objects, Beliefs, Reports, Commands, Events].into_iter().enumerate() {
          let n = required.0[i];
          if n > 0 {
            let mut short = required;
            short.0[i] -= 1;
            assert_eq!(required.reserve(short), Err(Capacity { resource, required: n, supplied: n - 1 }));
          }
        }
        let mut u = required.reserve(required).unwrap();
        u.record(required);
        u.record(Counts::default());
        assert_eq!((u.peak, u.current), (required, Counts::default()));
      }
    }
  }
}
