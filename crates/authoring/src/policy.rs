// SPDX-License-Identifier: MIT OR Apache-2.0
//! Trusted host callbacks, never approval flags in untrusted requests.
use crate::{
  Diagnostic, Files, Result,
  project::Profile,
  proposal::{Edit, Proposal},
};

/// Highest risk of a local proposal. Executable and privileged changes are not representable.
#[derive(Debug, Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub enum Class {
  /// Adjust an existing parameter.
  Configuration,
  /// Edit relationships, names or instances.
  Composition,
  /// Change accepted dependency or decision records.
  Review,
  /// Shared scope requires maintainer review.
  Shared,
}
/// Trusted local policy. No automatic application in LAP v1.
#[derive(Default, Debug, Clone, Copy)]
pub enum Policy {
  /// No integration, even if a client claims permission.
  #[default]
  Inspect,
  /// Human review of local game edits.
  Local,
  /// Require a maintainer callback even for a scalar change.
  Shared,
}
impl Proposal {
  /// Derive risk from actual typed edits rather than requester metadata.
  pub fn class(&self) -> Class {
    self
      .edits
      .iter()
      .map(|e| match e {
        Edit::Set(_, _, field, _) if field.starts_with("value.") => Class::Configuration,
        Edit::UpdateLock | Edit::Decision(_) => Class::Review,
        _ => Class::Composition,
      })
      .max()
      .unwrap_or(Class::Review)
  }
  /// One synchronous approval and publication. Immutable policy, proposal and
  /// profile borrows last through publication. Host must recheck disk under its
  /// writer lock; no approval object can be saved or submitted through the wire.
  pub fn integrate(
    &self,
    profile: &Profile<'_>,
    current: &Files,
    policy: Policy,
    review: impl FnOnce(Class, &Proposal) -> bool,
    publish: impl FnOnce(&Files, &Files) -> Result<()>,
  ) -> Result<()> {
    let denied = || Diagnostic::new("authority.denied", "independent host approval required", "proposal");
    let class = match policy {
      Policy::Inspect => return Err(denied()),
      Policy::Local => self.class(),
      Policy::Shared => Class::Shared,
    };
    self.intent.ready().map_err(|s| Diagnostic::new("intent.unresolved", s, "proposal"))?;
    self.validate(profile, current)?;
    if !review(class, self) {
      return Err(denied());
    }
    publish(&self.base, &self.proposed)
  }
}

#[test]
fn no_permission_or_unresolved_assumption_never_publishes() {
  use crate::{
    composition::game::Scalar,
    decisions::Intent,
    project::{fixture, with_village},
  };
  with_village(|profile| {
    let mut files = fixture();
    let edit = Edit::Set(
      "Game.legion".into(),
      "variant red_crystal".into(),
      "value.amount".into(),
      Scalar::Number(20),
    );
    let mut intent = Intent { requirements: vec!["twenty maximum hp".into()], ..Default::default() };
    let p = profile.propose(&files, intent.clone(), vec![edit.clone()]).unwrap();
    assert!(p.integrate(profile, &files, Policy::default(), |_, _| panic!(), |_, _| panic!()).is_err());
    assert!(p.integrate(profile, &files, Policy::Local, |_, _| false, |_, _| panic!()).is_err());
    p.integrate(
      profile,
      &files,
      Policy::Shared,
      |class, exact| class == Class::Shared && exact == &p,
      |a, b| {
        assert_ne!(a, b);
        Ok(())
      },
    )
    .unwrap();
    intent.questions.push("heal?".into());
    let pending = profile.propose(&files, intent, vec![edit]).unwrap();
    assert_eq!(
      pending.integrate(profile, &files, Policy::Local, |_, _| panic!(), |_, _| panic!()).unwrap_err().code,
      "intent.unresolved"
    );
    files.get_mut("Game.lock").unwrap().clear();
    assert_eq!(
      p.integrate(profile, &files, Policy::Local, |_, _| panic!(), |_, _| panic!()).unwrap_err().code,
      "conflict.stale"
    );
  });
}
