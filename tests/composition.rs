// SPDX-License-Identifier: MIT OR Apache-2.0
//! Test-only cross-target observations, not a host ABI.
use legion_composition::*;

/// Encode ordered paths, cost and resolved value, or an exact diagnostic.
// SAFETY: this standalone fixture owns its sole exported function name.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn inspect_plan(case: u32) -> u32 {
  if case > 5 {
    return u32::MAX;
  }
  let rule = |name, after| Rule {
    name,
    after,
    trigger: Trigger::Tick,
    failure: Failure::Atomic,
    behavior: Behavior::Native(Action {
      name: "add",
      arguments: vec!["n"],
      reads: vec![],
      writes: vec![State::Resource("score")],
      emits: vec![],
    }),
  };
  let cost = Cost { bytes: 8, work: 2 };
  let defs = [Composition {
    name: "score",
    intent: "increment twice",
    cost,
    parameters: vec![Parameter { name: "n", domain: Domain::Range(1, 9), default: Some(Value::Number(1)) }],
    requires: vec![State::Resource("score")],
    rules: vec![rule("a", if case == 3 { vec![] } else { vec!["b"] }), rule("b", vec![])],
    ..Default::default()
  }];
  let root = Instance {
    name: "game",
    target: "score",
    values: match case {
      1 => vec![("n", Value::Number(9))],
      2 => vec![("n", Value::Number(10))],
      _ => vec![],
    },
    ..Default::default()
  };
  let env = Environment {
    available: vec![State::Resource("score")],
    budget: if case == 4 { Cost::default() } else { cost },
    support: vec![Support {
      actions: vec!["add"],
      failure: if case == 5 { Failure::Independent } else { Failure::Atomic },
    }],
    ..Default::default()
  };
  match validate(&defs, &[], &root, &env) {
    Ok(plan) => {
      let Value::Number(n) = plan.root.values["n"] else {
        return 0;
      };
      let mut result = n as u32 * 100 + plan.cost.bytes as u32 * 10 + plan.cost.work as u32;
      for path in plan.order {
        result = result * 10
          + match path.as_str() {
            "game/a" => 1,
            "game/b" => 2,
            _ => 0,
          };
      }
      result
    }
    Err(d) => match (d.path.as_str(), d.reason, d.subject.as_str()) {
      ("game", "invalid value", "n") => 101,
      ("game", "ambiguous access", "a, b") => 102,
      ("game", "budget exceeded", "bytes") => 103,
      ("game/a", "unsupported action group", "Atomic") => 104,
      _ => 0,
    },
  }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
  for case in 0..=6 {
    println!("{}", inspect_plan(case));
  }
}
