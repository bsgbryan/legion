// SPDX-License-Identifier: MIT OR Apache-2.0
//! Durable, nonzero logical identities and exact immutable revision labels.
use std::{collections::BTreeMap, fmt, num::NonZeroU128, str::FromStr};

/// Persist once; neither a path nor a permission. Never serialize runtime indexes as IDs.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Id(NonZeroU128);

impl Id {
  /// Create locally from host-supplied random bytes. Reject the reserved zero ID.
  pub fn from_bytes(bytes: [u8; 16]) -> Result<Self, &'static str> {
    NonZeroU128::new(u128::from_be_bytes(bytes)).map(Self).ok_or("zero identity")
  }
  /// Opaque bytes, in display order.
  pub fn bytes(self) -> [u8; 16] { self.0.get().to_be_bytes() }
}

impl FromStr for Id {
  type Err = &'static str;
  fn from_str(text: &str) -> Result<Self, Self::Err> {
    if text.len() != 32 || !text.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) {
      return Err("expected 32 lowercase hex digits");
    }
    Self::from_bytes(u128::from_str_radix(text, 16).map_err(|_| "invalid identity")?.to_be_bytes())
  }
}
impl fmt::Display for Id {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{:032x}", self.0) }
}

/// Immutable source revision supplied by the trusted source provider, not a version range.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Revision(pub Id);

/// Assign dense indexes in identity order. Duplicate identities are never shadowed.
pub fn indexes(ids: impl IntoIterator<Item = Id>) -> Result<BTreeMap<Id, u32>, &'static str> {
  let mut result = BTreeMap::new();
  for id in ids {
    if result.insert(id, 0).is_some() { return Err("identity collision"); }
  }
  for (i, value) in result.values_mut().enumerate() {
    *value = u32::try_from(i).map_err(|_| "index overflow")?;
  }
  Ok(result)
}

#[test]
fn renaming_preserves_identity_and_reordering_preserves_indexes() {
  let a = Id::from_bytes([1;16]).unwrap();
  let b = Id::from_bytes([2;16]).unwrap();
  let renamed = ("new name", a.to_string().parse::<Id>().unwrap());
  assert_eq!(indexes([b, renamed.1]), indexes([a,b]));
  assert_eq!(indexes([b,a]).unwrap()[&a], 0);
  assert_eq!(indexes([a,a]), Err("identity collision"));
  assert!(Id::from_bytes([0;16]).is_err());
  assert!("F".repeat(32).parse::<Id>().is_err());
}
