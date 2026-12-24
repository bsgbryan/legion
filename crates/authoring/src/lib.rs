// SPDX-License-Identifier: MIT OR Apache-2.0
//! LAP v1: hosted authoring operations. No ambient I/O, authority or model calls.
use std::collections::BTreeMap;

/// Expose the same contract types to adapters without an additional dependency.
pub use legion_composition as composition;
/// Independently versioned authoring protocol.
pub const VERSION: u32 = 1;
/// Maximum serialized request size in bytes.
pub const REQUEST_LIMIT: usize = 65536;
/// Maximum serialized response size in bytes.
pub const RESPONSE_LIMIT: usize = 262144;
/// Explicit authorized source snapshot, including the exact dependency lock.
pub type Files = BTreeMap<String, String>;
/// Named scalar fields in a structured result.
pub type Row = BTreeMap<String, String>;
/// One failure; transport errors are separate from gameplay diagnostics.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Diagnostic {
  /// Stable machine category.
  pub code: &'static str,
  /// Human explanation.
  pub message: String,
  /// Source or operation, if known.
  pub subject: String,
}
impl Diagnostic {
  /// Attach the most specific available location without capturing prompts.
  pub fn new(code: &'static str, message: impl Into<String>, subject: impl Into<String>) -> Self {
    Self { code, message: message.into(), subject: subject.into() }
  }
}
impl From<&'static str> for Diagnostic {
  fn from(message: &'static str) -> Self {
    let code = match message {
      "lock mismatch" | "missing package" | "dependency cycle" | "unpinned part" => "dependency.invalid",
      "permission required" | "review required" | "stale approval" => "authority.denied",
      "missing evidence" => "evidence.missing",
      "budget exceeded" | "code limit" | "occurrence limit" => "resource.limit",
      "invalid value" | "invalid variant value" => "parameter.invalid",
      "identity collision" => "identity.collision",
      "unsupported target" | "unsupported action group" => "compatibility.unsupported",
      _ => "validation.failed",
    };
    Self::new(code, message, "")
  }
}
impl From<composition::Diagnostic> for Diagnostic {
  fn from(d: composition::Diagnostic) -> Self {
    Self::new("source.invalid", format!("{}: {}", d.reason, d.subject), d.path)
  }
}
/// Result returned by authoring operations.
pub type Result<T> = std::result::Result<T, Diagnostic>;
/// A page is always tied to a particular immutable session snapshot.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Cursor {
  /// Monotonic host-assigned view generation.
  pub revision: u64,
  /// First unreturned row.
  pub offset: usize,
}
/// Bounded disclosure of ordered results.
#[derive(Debug, Eq, PartialEq)]
pub struct Page<T> {
  /// Returned items.
  pub items: Vec<T>,
  /// Absent only at the end of this result set.
  pub next: Option<Cursor>,
}
/// Slice a deterministic query. Callers must advance revision on any input change.
pub fn page<T>(items: Vec<T>, revision: u64, cursor: Option<Cursor>, limit: usize) -> Result<Page<T>> {
  let start = cursor.unwrap_or(Cursor { revision, offset: 0 });
  if start.revision != revision {
    return Err(Diagnostic::new("conflict.stale", "view changed", "cursor"));
  }
  if !(1..=64).contains(&limit) || start.offset > items.len() {
    return Err(Diagnostic::new("resource.limit", "invalid page bounds", "cursor"));
  }
  let offset = start.offset + limit.min(items.len() - start.offset);
  let next = (offset < items.len()).then_some(Cursor { revision, offset });
  Ok(Page { items: items.into_iter().skip(start.offset).take(limit).collect(), next })
}
#[test]
fn cursor_never_crosses_views() {
  let result = page(vec![1, 2], 1, None, 1).unwrap();
  assert_eq!(result.items, [1]);
  assert_eq!(page(vec![1, 2], 2, result.next, 1).unwrap_err().code, "conflict.stale");
  assert_eq!(page(vec![1, 2], 1, result.next, 1).unwrap().items, [2]);
  assert!(page(vec![1], 1, None, 65).is_err());
}

pub mod project;
pub mod decisions;
pub mod proposal;
pub mod policy;
pub mod design;
