// SPDX-License-Identifier: MIT OR Apache-2.0
//! Cross-host byte observations for a forward-selected shared dependency.
use legion_composition::{
  Composition, Environment, decode,
  game::{Contract, Project},
  identity::{Id, Revision},
  locking::{Lock, Package},
  manifest,
  source::Document,
};
use std::collections::BTreeMap;

fn trace() -> Vec<u8> {
  let doc = Document::parse(
    "scene",
    r#"[game]
format = 1
id = "00000000000000000000000000000003"
tick = 60
[instance first]
id = "00000000000000000000000000000004"
package = "00000000000000000000000000000002"
"#,
  )
  .unwrap();
  let project = Project::read("scene", &BTreeMap::from([("scene", doc)])).unwrap();
  let id = |n: u128| Id::from_bytes(n.to_be_bytes()).unwrap();
  let mut packages = [2, 1].map(|n| Package {
    id: id(n),
    revision: Revision(id(n + 10)),
    implementation: Revision(id(n + 20)),
    dependencies: vec![],
  });
  packages[0].dependencies.push(id(1));
  let lock = Lock::resolve(&project.roots(), &packages).unwrap();
  let defs = ["use", "shared"].map(|name| Composition { name, intent: "fixture", ..Default::default() });
  let contracts: Vec<_> =
    packages.iter().zip(&defs).map(|(p, d)| Contract { package: p.clone(), definition: d }).collect();
  let game =
    project.build(&Lock::parse(&lock.render()).unwrap(), &contracts, &Environment::default()).unwrap();
  let mut bytes = manifest::encode(&game).unwrap();
  assert_eq!(decode::checked(&bytes, &game).unwrap(), game);
  bytes.extend_from_slice(lock.render().as_bytes());
  bytes
}

/// Read a test byte or return a sentinel outside the byte domain.
// SAFETY: the standalone fixture uniquely owns this exported symbol.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn build_byte(index: u32) -> u32 {
  static TRACE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
  TRACE.get_or_init(trace).get(index as usize).copied().map_or(256, u32::from)
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
  for byte in trace() {
    println!("{byte}");
  }
}
