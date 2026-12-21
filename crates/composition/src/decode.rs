// SPDX-License-Identifier: MIT OR Apache-2.0

//! Independent, bounded reader for the canonical LG26 game format.

use crate::Cost;
use crate::game::{Game, Occurrence, Scalar};
use crate::identity::{Id, Revision};
use crate::locking::{Lock, Package};
use std::collections::{BTreeMap, BTreeSet};

const MAX_BYTES: usize = 16 * 1024 * 1024;

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
  fn take(&mut self, len: usize) -> Result<&'a [u8], &'static str> {
    let (field, rest) = self.0.split_at_checked(len).ok_or("truncated manifest")?;
    self.0 = rest;
    Ok(field)
  }

  fn raw<const N: usize>(&mut self) -> Result<[u8; N], &'static str> {
    self.take(N)?.try_into().map_err(|_| "invalid field width")
  }

  fn id(&mut self) -> Result<Id, &'static str> {
    Id::from_bytes(self.raw()?)
  }

  fn word(&mut self) -> Result<u32, &'static str> {
    Ok(u32::from_le_bytes(self.raw()?))
  }

  fn size(&mut self) -> Result<usize, &'static str> {
    usize::try_from(self.word()?).map_err(|_| "size overflow")
  }

  fn count(&mut self, max: usize, error: &'static str) -> Result<usize, &'static str> {
    let count = self.size()?;
    if count > max { return Err(error); }
    Ok(count)
  }

  fn text(&mut self) -> Result<String, &'static str> {
    let len = self.count(4096, "text limit")?;
    let text = std::str::from_utf8(self.take(len)?).map_err(|_| "invalid UTF-8")?;
    Ok(text.to_owned())
  }

  fn scalar(&mut self) -> Result<Scalar, &'static str> {
    match self.raw()? {
      [0] => Ok(Scalar::Number(i64::from_le_bytes(self.raw()?))),
      [1] => match self.raw()? {
        [0] => Ok(Scalar::Flag(false)),
        [1] => Ok(Scalar::Flag(true)),
        _ => Err("invalid boolean"),
      },
      [2] => Ok(Scalar::Choice(self.text()?)),
      _ => Err("unknown scalar tag"),
    }
  }

  fn pairs<T>(&mut self, read: fn(&mut Self) -> Result<T, &'static str>)
    -> Result<BTreeMap<String, T>, &'static str>
  {
    let mut pairs = BTreeMap::new();
    for _ in 0..self.count(256, "binding limit")? {
      let key = self.text()?;
      if pairs.last_key_value().is_some_and(|(last, _)| last >= &key) {
        return Err("noncanonical binding order");
      }
      pairs.insert(key, read(self)?);
    }
    Ok(pairs)
  }

  fn finish(self) -> Result<(), &'static str> {
    if !self.0.is_empty() { return Err("trailing bytes"); }
    Ok(())
  }
}

fn sections(input: &[u8]) -> Result<(Id, [Reader<'_>; 4]), &'static str> {
  if input.len() > MAX_BYTES { return Err("manifest byte limit"); }
  let mut file = Reader(input);
  if file.take(4)? != b"LG26" { return Err("invalid manifest magic"); }
  if u16::from_le_bytes(file.raw()?) != 1 { return Err("unsupported manifest version"); }
  if u16::from_le_bytes(file.raw()?) != 0 { return Err("unsupported required features"); }
  if file.size()? != input.len() { return Err("manifest length mismatch"); }
  if file.word()? != 4 { return Err("invalid section count"); }
  let id = file.id()?;
  let mut directory = Reader(file.take(4 * 12)?);
  let mut section = |kind| {
    if directory.word()? != kind { return Err("unexpected section kind"); }
    if directory.size()? != input.len() - file.0.len() { return Err("invalid section offset"); }
    Ok(Reader(file.take(directory.size()?)?))
  };
  let result = [section(1)?, section(2)?, section(3)?, section(4)?];
  file.finish()?;
  Ok((id, result))
}

fn packages(mut input: Reader<'_>) -> Result<Vec<Package>, &'static str> {
  let count = input.count(4096, "package limit")?;
  let mut ids = Vec::new();
  let mut records = Vec::new();
  let mut remaining = 32_768;
  for _ in 0..count {
    let id = input.id()?;
    if ids.last().is_some_and(|last| *last >= id) { return Err("noncanonical package order"); }
    ids.push(id);
    let revision = Revision(input.id()?);
    let implementation = Revision(input.id()?);
    let edges = input.count(remaining, "dependency limit")?;
    remaining -= edges;
    // Forward references need the complete ID table. Borrow the bounded index
    // bytes instead of allocating a second graph or seeking outside the section.
    let indexes = Reader(input.take(edges * 4)?);
    records.push((id, revision, implementation, indexes));
  }
  input.finish()?;
  let mut result = Vec::new();
  for (id, revision, implementation, mut indexes) in records {
    let mut dependencies = Vec::new();
    while !indexes.0.is_empty() {
      let dep = *ids.get(indexes.size()?).ok_or("invalid dependency index")?;
      if dependencies.last().is_some_and(|last| *last >= dep) {
        return Err("noncanonical dependency order");
      }
      dependencies.push(dep);
    }
    result.push(Package { id, revision, implementation, dependencies });
  }
  Ok(result)
}

fn occurrences(mut input: Reader<'_>, packages: &[Package]) -> Result<Vec<Occurrence>, &'static str> {
  let mut result: Vec<Occurrence> = Vec::new();
  for _ in 0..input.count(255, "occurrence limit")? {
    let id = input.id()?;
    if result.last().is_some_and(|last| last.id >= id) {
      return Err("noncanonical occurrence order");
    }
    let bytes = input.raw()?;
    let variant = if bytes == [0; 16] { None } else { Some(Id::from_bytes(bytes)?) };
    let package = packages.get(input.size()?).ok_or("invalid package index")?.id;
    let values = input.pairs(Reader::scalar)?;
    let roles = input.pairs(Reader::text)?;
    result.push(Occurrence { id, variant, package, values, roles });
  }
  input.finish()?;
  Ok(result)
}

fn rule_order(mut input: Reader<'_>) -> Result<Vec<String>, &'static str> {
  let mut order = Vec::new();
  for _ in 0..input.count(65_536, "order limit")? {
    order.push(input.text()?);
  }
  input.finish()?;
  // Execution order is significant, not lexical. Borrow paths for uniqueness.
  let mut seen = BTreeSet::new();
  for path in &order {
    if !seen.insert(path) { return Err("duplicate rule path"); }
  }
  Ok(order)
}

/// Decode one complete LG26 v1 game without consulting host contracts.
///
/// # Errors
/// Returns an error for malformed, noncanonical or over-budget input, an
/// inconsistent package closure, or a failed structural game check.
pub fn decode(input: &[u8]) -> Result<Game, &'static str> {
  let (id, [mut settings, graph, instances, paths]) = sections(input)?;
  let tick = settings.word()?;
  let cost = Cost {
    bytes: u64::from_le_bytes(settings.raw()?),
    work: u64::from_le_bytes(settings.raw()?),
  };
  settings.finish()?;
  let packages = packages(graph)?;
  let occurrences = occurrences(instances, &packages)?;
  let mut roots: Vec<_> = occurrences.iter().map(|item| item.package).collect();
  roots.sort_unstable();
  roots.dedup();
  let lock = Lock::resolve(&roots, &packages)?;
  if lock.packages().count() != packages.len() { return Err("unreachable package"); }
  let order = rule_order(paths)?;
  let game = Game { id, tick, lock, occurrences, cost, order };
  game.check()?;
  Ok(game)
}

/// Decode and compare against an independently rebuilt, accepted game. An
/// arbitrary well-formed replacement is not equivalent to the accepted source.
pub fn checked(input: &[u8], accepted: &Game) -> Result<Game, &'static str> {
  let game = decode(input)?;
  if &game != accepted { return Err("manifest differs from accepted game"); }
  Ok(game)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn fixture() -> Vec<u8> {
    let mut bytes = b"LG26\x01\0\0\0".to_vec();
    bytes.extend(208_u32.to_le_bytes());
    bytes.extend(4_u32.to_le_bytes());
    bytes.extend([1; 16]);
    for word in [1_u32, 80, 20, 2, 100, 56, 3, 156, 48, 4, 204, 4] {
      bytes.extend(word.to_le_bytes());
    }
    bytes.extend(60_u32.to_le_bytes());
    bytes.extend([0; 16]);
    bytes.extend(1_u32.to_le_bytes());
    bytes.extend([2; 48]);
    bytes.extend(0_u32.to_le_bytes());
    bytes.extend(1_u32.to_le_bytes());
    bytes.extend([3; 16]);
    bytes.extend([0; 32]);
    bytes
  }

  #[test]
  fn strict_framing_and_counts() {
    let bytes = fixture();
    assert!(sections(&bytes).is_ok());
    for end in 0..bytes.len() {
      let mut short = bytes[..end].to_vec();
      if end >= 12 { short[8..12].copy_from_slice(&u32::try_from(end).unwrap().to_le_bytes()); }
      assert!(decode(&short).is_err());
    }
    for (offset, error) in [
      (0, "invalid manifest magic"), (4, "unsupported manifest version"),
      (6, "unsupported required features"), (8, "manifest length mismatch"),
      (12, "invalid section count"), (44, "unexpected section kind"),
      (48, "invalid section offset"), (76, "truncated manifest"),
      (100, "package limit"), (152, "dependency limit"), (156, "occurrence limit"),
      (192, "invalid package index"), (196, "binding limit"), (200, "binding limit"),
      (204, "order limit"),
    ] {
      let mut bad = bytes.clone();
      bad[offset..offset + 4].fill(255);
      assert_eq!(decode(&bad).err(), Some(error), "offset {offset}");
    }
    let mut unused = bytes;
    unused[156] = 0;
    unused[64] = 4;
    unused[72] = 160;
    unused[76] = 48;
    assert_eq!(decode(&unused).err(), Some("unreachable package"));
  }

  #[test]
  fn forward_edges_must_be_distinct_sorted_and_in_range() {
    let graph = |edges: &[u32]| {
      let mut bytes = 3_u32.to_le_bytes().to_vec();
      bytes.extend([1; 48]);
      bytes.extend(u32::try_from(edges.len()).unwrap().to_le_bytes());
      for index in edges { bytes.extend(index.to_le_bytes()); }
      for id in [2, 3] {
        bytes.extend([id; 48]);
        bytes.extend([0; 4]);
      }
      packages(Reader(&bytes))
    };
    let valid = graph(&[1, 2]).unwrap();
    assert_eq!(valid[0].dependencies, [valid[1].id, valid[2].id]);
    assert_eq!(graph(&[3]).err(), Some("invalid dependency index"));
    for edges in [[1, 1], [2, 1]] {
      assert_eq!(graph(&edges).err(), Some("noncanonical dependency order"));
    }
  }

  #[test]
  fn strict_scalars_bindings_and_rule_paths() {
    assert!(matches!(Reader(&[1, 1]).scalar(), Ok(Scalar::Flag(true))));
    assert!(matches!(Reader(&[0, 255, 255, 255, 255, 255, 255, 255, 255]).scalar(),
      Ok(Scalar::Number(-1))));
    assert!(matches!(Reader(b"\x02\x01\0\0\0x").scalar(), Ok(Scalar::Choice(s)) if s == "x"));
    assert_eq!(Reader(&[1, 2]).scalar().err(), Some("invalid boolean"));
    assert_eq!(Reader(&[3]).scalar().err(), Some("unknown scalar tag"));
    assert_eq!(Reader(&[1, 0, 0, 0, 255]).text().err(), Some("invalid UTF-8"));
    assert_eq!(Reader(&[1, 16, 0, 0]).text().err(), Some("text limit"));
    let mut pairs = Reader(b"\x02\0\0\0\x01\0\0\0z\0\0\0\0\x01\0\0\0a\0\0\0\0");
    assert_eq!(pairs.pairs(Reader::text).err(), Some("noncanonical binding order"));
    let paths = b"\x02\0\0\0\x01\0\0\0z\x01\0\0\0a";
    assert_eq!(rule_order(Reader(paths)).unwrap(), ["z", "a"]);
    let mut duplicate = *paths;
    duplicate[13] = b'z';
    assert_eq!(rule_order(Reader(&duplicate)).err(), Some("duplicate rule path"));
  }
}
