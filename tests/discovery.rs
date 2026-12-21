// SPDX-License-Identifier: MIT OR Apache-2.0
//! Test-only cross-target Catalog observations, not an ABI.
use legion_composition::{catalog::*, *};

/// Report independent observations for native and Wasm comparison.
// SAFETY: only this standalone test fixture exports this symbol.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn discover(case: u32) -> u32 {
  if case > 8 {
    return u32::MAX;
  }
  let defs = ["b", "a", "private"].map(|name| Composition {
    name,
    intent: "test",
    cost: Cost { bytes: 4, work: 1 },
    assurance: Assurance { evidence: vec!["fixture"], ..Default::default() },
    ..Default::default()
  });
  let entries: Vec<_> = defs
    .iter()
    .map(|d| {
      let mut e = Entry::new(if d.name == "private" { "hidden" } else { "game" }, d);
      e.claims = Claims {
        effects: vec![d.name],
        origin: "fixture",
        targets: vec![Target::Native, Target::Wasm],
        deterministic: true,
        code_bytes: Some(12),
        ..Default::default()
      };
      e.aliases.push("power");
      e
    })
    .collect();
  let catalog = Catalog::build(&entries, &["game"]).unwrap();
  let hits = catalog.search(&Query { term: Some("POWER"), ..Default::default() }).unwrap();
  let ctx = Context {
    target: if cfg!(target_arch = "wasm32") { Target::Wasm } else { Target::Native },
    environment: Environment { budget: Cost { bytes: 8, work: 2 }, ..Default::default() },
    code_budget: if case == 7 { 11 } else { 12 },
    linked: vec![("game", "a")],
    permissions: vec![],
    reviewed: vec![("game", "a"), ("game", "b")],
  };
  let need = Need { effects: vec!["a", "b"], ..Default::default() };
  let limits = Limits { width: 2, attempts: if case == 6 { 2 } else { 3 }, ..Default::default() };
  let report = catalog.propose(&need, &ctx, limits).unwrap();
  match case {
    0 => hits.len() as u32,
    1 => u32::from(hits[0].0.key() == ("game", "a") && hits[0].1 == Match::Alias),
    2 => report.partial.len() as u32,
    3 => report.solutions[0].assessment.code_bytes as u32,
    4 => report.solutions[0].assessment.cost.bytes as u32,
    5 => u32::from(report.solutions[0].roots == [("game", "a"), ("game", "b")]),
    6 => u32::from(report.incomplete && report.solutions.is_empty()),
    7 => {
      let d = &report.rejected[0].1;
      u32::from((d.path.as_str(), d.reason, d.subject.as_str()) == ("b", "budget exceeded", "code"))
    }
    _ => report.attempts as u32,
  }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
  for case in 0..=9 {
    println!("{}", discover(case));
  }
}
