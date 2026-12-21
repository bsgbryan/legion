// SPDX-License-Identifier: MIT OR Apache-2.0

//! Canonical LG26 version 1 gameplay manifests.

use crate::game::{Game, Occurrence, Scalar};
use crate::identity::{Id, indexes};
use std::collections::BTreeMap;

const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_TEXT: usize = 4096;
const HEADER: usize = 32;
const ENTRY: usize = 12;
const SECTIONS: usize = 4;
const TOO_LARGE: &str = "manifest byte limit";
const ALLOCATION: &str = "manifest allocation failed";

struct Writer(Vec<u8>);

impl Writer {
  fn append(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
    let len = self.0.len();
    if bytes.len() > MAX_BYTES - len { return Err(TOO_LARGE); }
    // Cap geometric growth too, even when a long string crosses a capacity boundary.
    if len + bytes.len() > self.0.capacity() {
      let target = (len + bytes.len()).next_power_of_two();
      self.0.try_reserve_exact(target - len).map_err(|_| ALLOCATION)?;
    }
    self.0.extend_from_slice(bytes);
    Ok(())
  }

  fn count(&mut self, count: usize) -> Result<(), &'static str> {
    self.append(&u32::try_from(count).map_err(|_| TOO_LARGE)?.to_le_bytes())
  }

  fn text(&mut self, text: &str) -> Result<(), &'static str> {
    if text.len() > MAX_TEXT { return Err("manifest text limit"); }
    self.count(text.len())?;
    self.append(text.as_bytes())
  }

  fn scalar(&mut self, value: &Scalar) -> Result<(), &'static str> {
    match value {
      Scalar::Number(number) => {
        self.append(&[0])?;
        self.append(&number.to_le_bytes())
      }
      Scalar::Flag(flag) => self.append(&[1, u8::from(*flag)]),
      Scalar::Choice(choice) => {
        self.append(&[2])?;
        self.text(choice)
      }
    }
  }

  fn package_index(&mut self, packages: &BTreeMap<Id, u32>, id: Id) -> Result<(), &'static str> {
    self.append(&packages.get(&id).ok_or("missing package")?.to_le_bytes())
  }

  fn occurrence(&mut self, item: &Occurrence, packages: &BTreeMap<Id, u32>) -> Result<(), &'static str> {
    self.append(&item.id.bytes())?;
    self.append(&item.variant.map_or([0; 16], Id::bytes))?;
    self.package_index(packages, item.package)?;
    self.count(item.values.len())?;
    for (key, value) in &item.values {
      self.text(key)?;
      self.scalar(value)?;
    }
    self.count(item.roles.len())?;
    for (role, participant) in &item.roles {
      self.text(role)?;
      self.text(participant)?;
    }
    Ok(())
  }

  fn patch(&mut self, offset: usize, value: usize) -> Result<(), &'static str> {
    let word = u32::try_from(value).map_err(|_| TOO_LARGE)?;
    self.0[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    Ok(())
  }

  fn section(&mut self, kind: usize, start: usize) -> Result<(), &'static str> {
    let entry = HEADER + (kind - 1) * ENTRY;
    self.patch(entry, kind)?;
    self.patch(entry + 4, start)?;
    self.patch(entry + 8, self.0.len() - start)
  }
}

/// Encode a checked game without changing its authoring order. Package and
/// occurrence records ascend by identity; rule paths retain execution order.
///
/// Returns an error for invalid games, text exceeding 4,096 UTF-8 bytes,
/// manifests exceeding 16 MiB including the directory, or failed reservations.
pub fn encode(game: &Game) -> Result<Vec<u8>, &'static str> {
  game.check()?;
  let mut out = Writer(Vec::new());
  out.append(b"LG26")?;
  out.append(&1u16.to_le_bytes())?;
  out.append(&0u16.to_le_bytes())?;
  out.count(0)?;
  out.count(SECTIONS)?;
  out.append(&game.id.bytes())?;
  out.append(&[0; ENTRY * SECTIONS])?;

  let start = out.0.len();
  out.append(&game.tick.to_le_bytes())?;
  out.append(&game.cost.bytes.to_le_bytes())?;
  out.append(&game.cost.work.to_le_bytes())?;
  out.section(1, start)?;

  let start = out.0.len();
  let packages = indexes(game.lock.packages().map(|package| package.id))?;
  out.count(packages.len())?;
  for package in game.lock.packages() {
    out.append(&package.id.bytes())?;
    out.append(&package.revision.0.bytes())?;
    out.append(&package.implementation.0.bytes())?;
    out.count(package.dependencies.len())?;
    for &dependency in &package.dependencies {
      out.package_index(&packages, dependency)?;
    }
  }
  out.section(2, start)?;

  let start = out.0.len();
  out.count(game.occurrences.len())?;
  // Game::check already guarantees strict identity order.
  for item in &game.occurrences { out.occurrence(item, &packages)?; }
  out.section(3, start)?;

  let start = out.0.len();
  out.count(game.order.len())?;
  for path in &game.order { out.text(path)?; }
  out.section(4, start)?;
  out.patch(8, out.0.len())?;
  Ok(out.0)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::Cost;
  use crate::identity::Revision;
  use crate::locking::{Lock, Package};

  #[test]
  fn single_package_golden() {
    let id = |last| Id::from_bytes([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, last]).unwrap();
    let package = Package {
      id: id(2), revision: Revision(id(3)), implementation: Revision(id(4)), dependencies: vec![],
    };
    let game = Game {
      id: id(1), tick: 60, lock: Lock::resolve(&[id(2)], &[package]).unwrap(),
      occurrences: vec![Occurrence {
        id: id(5), variant: None, package: id(2), values: BTreeMap::new(), roles: BTreeMap::new(),
      }],
      cost: Cost { bytes: 0, work: 0 }, order: vec![],
    };
    let expected: [u8; 208] = [
      76, 71, 50, 54, 1, 0, 0, 0, 208, 0, 0, 0, 4, 0, 0, 0,
      0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1,
      1, 0, 0, 0, 80, 0, 0, 0, 20, 0, 0, 0,
      2, 0, 0, 0, 100, 0, 0, 0, 56, 0, 0, 0,
      3, 0, 0, 0, 156, 0, 0, 0, 48, 0, 0, 0,
      4, 0, 0, 0, 204, 0, 0, 0, 4, 0, 0, 0,
      60, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
      1, 0, 0, 0,
      0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2,
      0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3,
      0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4,
      0, 0, 0, 0, 1, 0, 0, 0,
      0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5,
      0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
      0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    assert_eq!(encode(&game).unwrap(), expected);
  }

  #[test]
  fn scalar_tags_and_utf8_lengths() {
    let mut out = Writer(Vec::new());
    out.scalar(&Scalar::Number(-2)).unwrap();
    out.scalar(&Scalar::Flag(false)).unwrap();
    out.scalar(&Scalar::Flag(true)).unwrap();
    out.scalar(&Scalar::Choice("é".into())).unwrap();
    assert_eq!(out.0, [0, 254, 255, 255, 255, 255, 255, 255, 255, 1, 0, 1, 1, 2, 2, 0, 0, 0, 195, 169]);
  }

  #[test]
  fn inclusive_byte_limits() {
    let mut out = Writer(Vec::new());
    let mut text = "é".repeat(2048);
    out.text(&text).unwrap();
    text.push('x');
    assert_eq!(out.text(&text), Err("manifest text limit"));
    assert_eq!(out.0.len(), 4100);
    let mut out = Writer(Vec::new());
    for _ in 0..4096 { out.append(&[0; 4096]).unwrap(); }
    assert_eq!(out.append(&[1]), Err("manifest byte limit"));
    assert_eq!(out.0.len(), MAX_BYTES);
  }
}
