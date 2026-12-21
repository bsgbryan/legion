// SPDX-License-Identifier: MIT OR Apache-2.0
//! In-memory LAP reports. Never open a supplied path, spawn a compiler or authorize a build.
use super::{Plan, Use};
use legion_authoring::{Diagnostic, Files, Result, Row};

fn explain(item: &Use) -> Row {
  Row::from([
    ("instance".into(), item.instance.to_string()),
    ("implementation".into(), format!("{:?}", item.implementation)),
    ("binding".into(), format!("{:?}", item.slot)),
    ("rules".into(), item.implementation.rules().join(",")),
  ])
}

/// Rebuild the accepted village and return read-only planning or exact generated-source evidence.
/// Verification is byte equality, not a review of arbitrary Rust or linked artifacts.
pub fn report(files: &Files, op: &str, args: &Row) -> Result<Vec<Row>> {
  let key = match op {
    "build.plan" | "build.estimate" | "artifact.inspect" => None,
    "build.explain" => Some("id"),
    "build.compare" => Some("amount"),
    "artifact.verify" => Some("rust"),
    _ => return Err(Diagnostic::new("protocol.unknown", "unknown report", op)),
  };
  if let Some(k) = args.keys().find(|k| Some(k.as_str()) != key) {
    return Err(Diagnostic::new("request.invalid", "unexpected argument", k));
  }
  let arg = match key {
    Some(k) => args
      .get(k)
      .filter(|v| !v.trim().is_empty())
      .ok_or_else(|| Diagnostic::new("request.missing", "required argument", k))?
      .as_str(),
    None => "",
  };
  let plan = Plan::build(files)?;
  let row = match op {
    "build.plan" => return Ok(plan.uses().iter().map(explain).collect()),
    "build.explain" => {
      let id = arg.parse()?;
      explain(
        plan
          .uses()
          .iter()
          .find(|u| u.instance == id)
          .ok_or_else(|| Diagnostic::new("identity.unknown", "unselected occurrence", arg))?,
      )
    }
    "build.estimate" => {
      let layout = plan.layout();
      Row::from([
        ("state_bytes".into(), layout.state_bytes.to_string()),
        ("simulation_bytes".into(), layout.simulation_bytes.to_string()),
        ("packages".into(), layout.packages.to_string()),
        ("rules".into(), layout.rules.to_string()),
      ])
    }
    "build.compare" => {
      let amount = arg
        .parse::<u32>()
        .ok()
        .filter(|v| (1..=100).contains(v) && arg.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| Diagnostic::new("request.invalid", "expected decimal 1..100", "amount"))?;
      Row::from([("change".into(), format!("{:?}", plan.compare_amount(amount)?))])
    }
    "artifact.inspect" => Row::from([("rust".into(), plan.rust())]),
    "artifact.verify" => {
      if plan.rust() != arg {
        return Err(Diagnostic::new("artifact.mismatch", "generated Rust differs", "rust"));
      }
      Row::from([("status".into(), "verified".into())])
    }
    _ => unreachable!(),
  };
  Ok(vec![row])
}
