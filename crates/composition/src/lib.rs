// SPDX-License-Identifier: MIT OR Apache-2.0

//! In-memory Composition contracts. Names borrow authoring text; collections
//! belong to the build host. No executable scripts or runtime dependencies.

pub mod catalog;
pub mod decode;
pub mod game;
pub mod identity;
pub mod locking;
pub mod manifest;
pub mod river;
pub mod source;
pub mod targets;
#[path = "../examples/village/mod.rs"]
pub mod village;
mod validate;
pub use validate::*;
mod resolve;
pub use resolve::*;

/// A fixed-width authoring value, independent of host pointer size.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Value<'a> {
  /// Signed quantity in the units defined by the contract.
  Number(i64),
  /// Explicit on/off choice.
  Flag(bool),
  /// A named choice, not executable text.
  Choice(&'a str),
}

/// Domain of permitted argument values.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Domain<'a> {
  /// Inclusive minimum and maximum.
  Range(i64, i64),
  /// Either boolean value.
  Boolean,
  /// Nonempty list of distinct alternatives.
  Choices(Vec<&'a str>),
}

impl Domain<'_> {
  /// Reject malformed domains even if a particular value happens to match.
  pub fn valid(&self) -> bool {
    match self {
      Self::Range(min, max) => min <= max,
      Self::Boolean => true,
      Self::Choices(items) => !items.is_empty() && items.iter().enumerate().all(|(i, item)|
        !item.trim().is_empty() && !items[..i].contains(item)),
    }
  }

  /// Exact type and range check. There are no implicit numeric conversions.
  pub fn accepts(&self, value: Value<'_>) -> bool {
    self.valid() && match (self, value) {
      (Self::Range(min, max), Value::Number(n)) => (*min..=*max).contains(&n),
      (Self::Boolean, Value::Flag(_)) => true,
      (Self::Choices(items), Value::Choice(item)) => items.contains(&item),
      _ => false,
    }
  }
}

/// A named configuration input. No default means a binding is required.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Parameter<'a> {
  /// Local name.
  pub name: &'a str,
  /// Legal values.
  pub domain: Domain<'a>,
  /// Accepted fallback, never inferred by the resolver.
  pub default: Option<Value<'a>>,
}

/// State addressed through a participant role or shared by the simulation.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum State<'a> {
  /// Local role and component name, e.g. (buyer, gold).
  Component(&'a str, &'a str),
  /// Named shared resource, not a platform permission.
  Resource(&'a str),
}

/// Failure contract of an ordered action group.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
  /// Continue even if an earlier action fails.
  Independent,
  /// Stop on failure; prior successes remain.
  Conditional,
  /// Commit all required effects or none; requires explicit provider support.
  Atomic,
  /// Optional presentation only, never authoritative state changes.
  BestEffort,
}

/// What starts a rule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Trigger<'a> {
  /// One invocation per simulation tick.
  Tick,
  /// An incoming named event.
  Event(&'a str),
}

/// One declared operation. Its name refers to reviewed native behavior.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Action<'a> {
  /// Operation name.
  pub name: &'a str,
  /// Local parameter names used by this operation, in argument order.
  pub arguments: Vec<&'a str>,
  /// State observed, even on failure.
  pub reads: Vec<State<'a>>,
  /// Authoritative state changed on success.
  pub writes: Vec<State<'a>>,
  /// Ordered gameplay events produced on success.
  pub emits: Vec<&'a str>,
}

/// Compiled primitive or declarative grouping of existing actions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Behavior<'a> {
  /// A single native implementation.
  Native(Action<'a>),
  /// Execute in declaration order if every named predicate holds.
  When {
    /// Predicate name and the state inspected by that predicate.
    conditions: Vec<(&'a str, State<'a>)>,
    /// Nonempty list of operations.
    actions: Vec<Action<'a>>,
  },
}

impl<'a> Behavior<'a> {
  /// Operations in semantic order regardless of implementation form.
  pub fn actions(&self) -> &[Action<'a>] {
    match self {
      Self::Native(action) => std::slice::from_ref(action),
      Self::When { actions, .. } => actions,
    }
  }
}

/// One unit of work with explicit ordering and failure behavior.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Rule<'a> {
  /// Local identity.
  pub name: &'a str,
  /// Input signal.
  pub trigger: Trigger<'a>,
  /// Earlier rules or parts in this definition.
  pub after: Vec<&'a str>,
  /// Required failure semantics.
  pub failure: Failure,
  /// How this rule is implemented.
  pub behavior: Behavior<'a>,
}

/// Declared upper bounds per occurrence, excluding nested parts.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Cost {
  /// Persistent bytes.
  pub bytes: u64,
  /// Maximum work units per completed tick.
  pub work: u64,
}

/// Human-readable evidence, not a proof or an authorization.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Assurance<'a> {
  /// Preconditions and restrictions that need human review.
  pub constraints: Vec<&'a str>,
  /// Observable promises in addition to typed failure semantics.
  pub guarantees: Vec<&'a str>,
  /// References to fixtures or reports supporting these promises.
  pub evidence: Vec<&'a str>,
}

/// Reusable authoring definition. Scalar data and executable rules stay distinct.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Composition<'a> {
  /// Name within the supplied set of definitions.
  pub name: &'a str,
  /// Human purpose, not an executable prompt.
  pub intent: &'a str,
  /// Public configuration surface.
  pub parameters: Vec<Parameter<'a>>,
  /// Named participants, bound separately at each use.
  pub roles: Vec<&'a str>,
  /// Required components and resources.
  pub requires: Vec<State<'a>>,
  /// State supplied by this occurrence.
  pub provides: Vec<State<'a>>,
  /// Explicitly bound children, not inherited state.
  pub parts: Vec<Part<'a>>,
  /// Explicit local rules.
  pub rules: Vec<Rule<'a>>,
  /// Resource limits.
  pub cost: Cost,
  /// Reviewable rationale and verification references.
  pub assurance: Assurance<'a>,
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn domains_are_exact_and_inclusive() {
    let range = Domain::Range(-1, 10);
    for n in [-1, 0, 10] { assert!(range.accepts(Value::Number(n))); }
    for n in [i64::MIN, -2, 11, i64::MAX] { assert!(!range.accepts(Value::Number(n))); }
    assert!(!range.accepts(Value::Flag(true)));
    assert!(Domain::Boolean.accepts(Value::Flag(false)));
    assert!(Domain::Choices(vec!["keep", "replace"]).accepts(Value::Choice("keep")));
    assert!(!Domain::Choices(vec!["keep"]).accepts(Value::Choice("Keep")));
    for invalid in [Domain::Range(2, 1), Domain::Choices(vec![]), Domain::Choices(vec![" "]),
                    Domain::Choices(vec!["keep", "keep"])] {
      assert!(!invalid.valid());
    }
  }
}
