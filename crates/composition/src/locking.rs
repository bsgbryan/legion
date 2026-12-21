// SPDX-License-Identifier: MIT OR Apache-2.0

//! Exact, in-memory package locks. Each LF-terminated record is `root` or
//! `package`, then ID, source revision, implementation revision and zero or
//! more direct dependency IDs. Tokens use one ASCII space; IDs and revisions
//! are nonzero 32-digit lowercase hex. Records and edges ascend by ID.
//! The empty string locks no roots. No resolution or update performs I/O.

use crate::identity::{Id, Revision};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

const MAX_AVAILABLE: usize = 65_536;
const MAX_PACKAGES: usize = 4_096;
const MAX_EDGES: usize = 32_768;
// Longest tag, three space-prefixed labels, LF, plus space-prefixed edges.
const MAX_BYTES: usize = MAX_PACKAGES * (7 + 3 * 33 + 1) + MAX_EDGES * 33;

/// A provider's exact package declaration, not a version range.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Package {
  /// Stable logical identity.
  pub id: Id,
  /// Exact source revision.
  pub revision: Revision,
  /// Exact executable implementation revision.
  pub implementation: Revision,
  /// Distinct direct dependencies, sorted in a resolved lock.
  pub dependencies: Vec<Id>,
}

/// Owned, acyclic closure of an explicit set of roots.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Lock {
  roots: BTreeSet<Id>,
  packages: BTreeMap<Id, Package>,
}

/// Reviewable replacement. Accept by retaining `lock`; discard to roll back.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Update {
  /// Fully resolved candidate, independent of the previous lock.
  pub lock: Lock,
  /// Added, removed or altered records, including root status, in ID order.
  pub changed: Vec<Id>,
  /// Direct and transitive consumers in either graph, in ID order. A changed
  /// package also appears here if it consumes another changed package.
  pub consumers: Vec<Id>,
}

impl Lock {
  /// Resolve at most 4,096 packages and 32,768 direct edges from at most
  /// 65,536 available declarations. Reject duplicate roots and available IDs;
  /// check edges, missing dependencies and cycles only in the selected closure.
  pub fn resolve(roots: &[Id], available: &[Package]) -> Result<Lock, &'static str> {
    if available.len() > MAX_AVAILABLE { return Err("available package limit"); }
    if roots.len() > MAX_PACKAGES { return Err("locked package limit"); }
    let mut index = BTreeMap::new();
    for package in available {
      if index.insert(package.id, package).is_some() { return Err("duplicate package"); }
    }
    let unique: BTreeSet<_> = roots.iter().copied().collect();
    if unique.len() != roots.len() { return Err("duplicate root"); }

    // Explicit DFS exit frames keep deep chains off the host call stack.
    let mut stack: Vec<_> = unique.iter().rev().map(|&id| (id, false)).collect();
    let mut active = BTreeSet::new();
    let mut packages = BTreeMap::new();
    let mut remaining = MAX_EDGES;
    while let Some((id, exiting)) = stack.pop() {
      if exiting {
        active.remove(&id);
        continue;
      }
      if active.contains(&id) { return Err("dependency cycle"); }
      if packages.contains_key(&id) { continue; }
      let source = *index.get(&id).ok_or("missing package")?;
      if packages.len() == MAX_PACKAGES { return Err("locked package limit"); }
      remaining = remaining.checked_sub(source.dependencies.len()).ok_or("dependency limit")?;
      let mut package = source.clone();
      package.dependencies.sort_unstable();
      if package.dependencies.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err("duplicate dependency");
      }
      active.insert(id);
      stack.push((id, true));
      stack.extend(package.dependencies.iter().rev().map(|&dep| (dep, false)));
      packages.insert(id, package);
    }
    Ok(Self { roots: unique, packages })
  }

  /// Decode canonical text only. Reject unreachable records, inconsistent
  /// graphs, noncanonical ordering or whitespace, and oversized inputs.
  pub fn parse(text: &str) -> Result<Lock, &'static str> {
    if text.len() > MAX_BYTES { return Err("lock byte limit"); }
    let mut roots = Vec::new();
    let mut packages = Vec::new();
    let mut remaining = MAX_EDGES;
    for line in text.split_terminator('\n') {
      if packages.len() == MAX_PACKAGES { return Err("locked package limit"); }
      let mut fields = line.split(' ');
      let root = match fields.next() {
        Some("root") => true,
        Some("package") => false,
        _ => return Err("invalid lock record"),
      };
      let mut label = || fields.next().ok_or("incomplete lock record")?.parse::<Id>();
      let id = label()?;
      let revision = Revision(label()?);
      let implementation = Revision(label()?);
      let mut dependencies = Vec::new();
      for field in fields {
        remaining = remaining.checked_sub(1).ok_or("dependency limit")?;
        dependencies.push(field.parse()?);
      }
      if root { roots.push(id); }
      packages.push(Package { id, revision, implementation, dependencies });
    }
    let lock = Self::resolve(&roots, &packages)?;
    if lock.packages.len() != packages.len() { return Err("unreachable package"); }
    if lock.render() != text { return Err("noncanonical lock"); }
    Ok(lock)
  }

  /// Render one stable LF-terminated line per selected ID, without a summary.
  pub fn render(&self) -> String {
    let mut text = String::new();
    for package in self.packages() {
      let tag = if self.roots.contains(&package.id) { "root" } else { "package" };
      write!(text, "{tag} {} {} {}", package.id, package.revision.0, package.implementation.0)
        .expect("writing to String cannot fail");
      for dep in &package.dependencies {
        write!(text, " {dep}").expect("writing to String cannot fail");
      }
      text.push('\n');
    }
    text
  }

  /// Require exact roots, selected IDs, revisions, implementations and edges.
  /// Never refresh a stale lock implicitly.
  pub fn verify(&self, roots: &[Id], available: &[Package]) -> Result<(), &'static str> {
    if *self != Self::resolve(roots, available)? { return Err("lock mismatch"); }
    Ok(())
  }

  /// Iterate selected declarations in ascending identity order.
  pub fn packages(&self) -> impl Iterator<Item = &Package> {
    self.packages.values()
  }

  /// Propose an explicit re-resolution without mutating the accepted lock.
  /// Traverse each graph separately so a removed edge cannot form a path
  /// with a newly added edge that never coexisted with it.
  pub fn propose_update(&self, roots: &[Id], available: &[Package]) -> Result<Update, &'static str> {
    let lock = Self::resolve(roots, available)?;
    let ids: BTreeSet<_> = self.packages.keys().chain(lock.packages.keys()).copied().collect();
    let changed: Vec<_> = ids.into_iter().filter(|id| {
      self.packages.get(id) != lock.packages.get(id) || self.roots.contains(id) != lock.roots.contains(id)
    }).collect();
    let mut consumers = self.consumers(&changed);
    consumers.extend(lock.consumers(&changed));
    Ok(Update { lock, changed, consumers: consumers.into_iter().collect() })
  }

  fn consumers(&self, changed: &[Id]) -> BTreeSet<Id> {
    let mut reverse = BTreeMap::<Id, Vec<Id>>::new();
    for package in self.packages() {
      for &dep in &package.dependencies {
        reverse.entry(dep).or_default().push(package.id);
      }
    }
    let mut pending = changed.to_vec();
    let mut result = BTreeSet::new();
    while let Some(id) = pending.pop() {
      if let Some(parents) = reverse.remove(&id) {
        for parent in parents {
          if result.insert(parent) { pending.push(parent); }
        }
      }
    }
    result
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn id(n: usize) -> Id { Id::from_bytes((n as u128).to_be_bytes()).unwrap() }

  fn package(n: usize, deps: &[usize]) -> Package {
    Package {
      id: id(n), revision: Revision(id(10)), implementation: Revision(id(11)),
      dependencies: deps.iter().copied().map(id).collect(),
    }
  }

  #[test]
  fn permutations_and_unselected_graphs_do_not_change_bytes() {
    let mut input = [package(1, &[3, 2]), package(2, &[3]), package(3, &[]), package(4, &[4, 5])];
    let lock = Lock::resolve(&[id(2), id(1)], &input).unwrap();
    assert_eq!(lock.packages().map(|p| p.id).collect::<Vec<_>>(), [id(1), id(2), id(3)]);
    let text = lock.render();
    assert_eq!(text, format!("root {a} {r} {i} {b} {c}\nroot {b} {r} {i} {c}\npackage {c} {r} {i}\n",
      a = id(1), b = id(2), c = id(3), r = id(10), i = id(11)));
    assert_eq!(Lock::parse(&text), Ok(lock.clone()));
    input[0].dependencies.reverse();
    input.reverse();
    assert_eq!(lock.verify(&[id(1), id(2)], &input), Ok(()));
    assert_eq!(lock.verify(&[id(1)], &input), Err("lock mismatch"));
    assert_eq!(Lock::parse(""), Lock::resolve(&[], &input));
  }

  #[test]
  fn localized_update_and_rollback() {
    let roots = [id(1)];
    let mut input = [package(1, &[2]), package(2, &[3]), package(3, &[])];
    let lock = Lock::resolve(&roots, &input).unwrap();
    let before = lock.render();
    input[2].revision = Revision(id(12));
    assert_eq!(lock.verify(&roots, &input), Err("lock mismatch"));
    let update = lock.propose_update(&roots, &input).unwrap();
    assert_eq!(update.changed, [id(3)]);
    assert_eq!(update.consumers, [id(1), id(2)]);
    assert_eq!(update.lock.render(), before.replace(&format!("package {} {}", id(3), id(10)),
      &format!("package {} {}", id(3), id(12))));
    assert_eq!(update.lock.verify(&roots, &input), Ok(()));
    input[2].implementation = Revision(id(13));
    assert_eq!(update.lock.verify(&roots, &input), Err("lock mismatch"));
    input[2].dependencies.push(id(1));
    assert_eq!(lock.propose_update(&roots, &input), Err("dependency cycle"));
    assert_eq!(lock.render(), before);
    assert_eq!(Lock::parse(&before), Ok(lock));
  }

  #[test]
  fn replacement_reports_old_and_new_consumers() {
    let roots = [id(1), id(2)];
    let old = [package(1, &[3]), package(2, &[]), package(3, &[])];
    let new = [package(1, &[]), package(2, &[4]), package(4, &[])];
    let lock = Lock::resolve(&roots, &old).unwrap();
    let update = lock.propose_update(&roots, &new).unwrap();
    assert_eq!(update.changed, [id(1), id(2), id(3), id(4)]);
    assert_eq!(update.consumers, roots);
    assert!(lock.propose_update(&roots, &old).unwrap().changed.is_empty());
  }

  #[test]
  fn invalid_graphs_and_text() {
    let a = id(1);
    let b = id(2);
    let c = id(3);
    let p = package(1, &[]);
    assert_eq!(Lock::resolve(&[a, a], &[]), Err("duplicate root"));
    assert_eq!(Lock::resolve(&[], &[p.clone(), p]), Err("duplicate package"));
    assert_eq!(Lock::resolve(&[a], &[package(1, &[2, 2])]), Err("duplicate dependency"));
    assert_eq!(Lock::resolve(&[a], &[package(1, &[2])]), Err("missing package"));
    let root = format!("root {a} {b} {c}");
    let leaf = format!("package {b} {b} {c}\n");
    assert_eq!(Lock::parse(&leaf), Err("unreachable package"));
    assert_eq!(Lock::parse(&format!("{root} {a}\n")), Err("dependency cycle"));
    assert_eq!(Lock::parse(&format!("{leaf}{root} {b}\n")), Err("noncanonical lock"));
    for text in [root.clone(), format!("{root}\r\n"), format!("{root}\n\n"),
      format!("{root} {c} {b}\n{leaf}package {c} {b} {c}\n"), format!("{root}\n{root}\n"),
      format!("{root}  {b}\n{leaf}"), format!("root {:032x} {b} {c}\n", 0),
      format!("root {:032X} {b} {c}\n", 15), "root\n".into(), "unknown\n".into()] {
      assert!(Lock::parse(&text).is_err(), "{text:?}");
    }
  }

  #[test]
  fn bounded_deep_graph_and_input_limits() {
    let mut chain: Vec<_> = (1..=MAX_PACKAGES).map(|n| package(n, &[n + 1])).collect();
    chain.last_mut().unwrap().dependencies.clear();
    let roots = [id(1)];
    let lock = Lock::resolve(&roots, &chain).unwrap();
    assert_eq!(Lock::parse(&lock.render()), Ok(lock));
    chain.last_mut().unwrap().dependencies.push(id(MAX_PACKAGES + 1));
    chain.push(package(MAX_PACKAGES + 1, &[]));
    assert_eq!(Lock::resolve(&roots, &chain), Err("locked package limit"));
    let mut wide = package(1, &[]);
    wide.dependencies = vec![id(2); MAX_EDGES + 1];
    assert_eq!(Lock::resolve(&roots, &[wide]), Err("dependency limit"));
    assert_eq!(Lock::resolve(&[], &vec![package(1, &[]); MAX_AVAILABLE + 1]), Err("available package limit"));
    assert_eq!(Lock::parse(&" ".repeat(MAX_BYTES + 1)), Err("lock byte limit"));
  }
}
