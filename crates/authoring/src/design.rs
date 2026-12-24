// SPDX-License-Identifier: MIT OR Apache-2.0
//! Hosted, read-only design investigation. Original AI-assisted extension of
//! Bryan Maynard's Legion examples. Only the closed public fixtures enter this view.
use crate::{
  Diagnostic, Result, Row,
  composition::{Composition, Domain, State, river, village},
};
use std::collections::{BTreeMap, BTreeSet};

type Text = &'static str;
struct Contract {
  definition: Composition<'static>,
  scope: Text,
  effect: Text,
  needs: &'static [Text],
  excludes: Text,
  example: Text,
  counterexample: Text,
}

// Semantic edges are narrower than the underlying storage reads. Never join
// arbitrary project definitions to these declarations by display name.
fn contract(scope: Text, definition: Composition<'static>) -> Result<Contract> {
  let (effect, needs, excludes, example, counterexample): (
    Text,
    &'static [Text],
    Text,
    Text,
    Text,
  ) = match (scope, definition.name) {
    ("village", "Pickup") => (
      "max-health",
      &[],
      "heal",
      "3/10 becomes 3/20 with ten more capacity",
      "13/20 needs separate healing",
    ),
    ("village", "LockedDoor") => (
      "unlock",
      &[],
      "move",
      "Spend silver and unlock together",
      "Unlocking does not cross the threshold",
    ),
    ("village", "Haste") => (
      "refresh",
      &[],
      "permanent,stack",
      "Refresh one bonus after expiry",
      "A second dose does not double speed",
    ),
    ("village", "Repair") => (
      "repair",
      &[],
      "free-repair",
      "One coin for ten durability while open",
      "Closed shop cannot collect payment",
    ),
    ("river", "Know a Place") => {
      ("place", &[], "preference", "Recognize a visited landing", "A wider camera teaches nothing")
    }
    ("river", "Notice Something") => (
      "notice",
      &["place"],
      "omniscience",
      "Visible light during a pause",
      "Speech in an accepted exchange can mask light",
    ),
    ("river", "Remember an Experience") => (
      "experience",
      &["notice"],
      "permanent-memory",
      "Retain a noticed visit",
      "A story is not a visit",
    ),
    ("river", "Expect Something") => (
      "prediction",
      &["experience"],
      "certainty",
      "Learn from a previous visit",
      "The current may change",
    ),
    ("river", "Develop an Attachment") => (
      "preference",
      &["experience", "prediction"],
      "assigned-favorite",
      "A visit can shape later choices",
      "A report alone grants no attachment",
    ),
    ("river", "Receive an Account") => (
      "report",
      &[],
      "experience,truth",
      "Hear an attributed claim during an exchange",
      "Silent delivery teaches nothing",
    ),
    ("river", "Wonder About Something") => (
      "curiosity",
      &["report"],
      "preference",
      "A fresh report can leave a question",
      "Expired testimony cannot keep it alive",
    ),
    ("river", "Investigate a Question") => (
      "investigate",
      &["curiosity", "notice"],
      "certainty",
      "Seek evidence at the reported landing",
      "Cloudy darkness is inconclusive",
    ),
    ("river", "Recognize Someone") => (
      "identity",
      &[],
      "relationship",
      "Match a durable individual",
      "Slot reuse does not transfer identity",
    ),
    ("river", "Remember an Encounter") => (
      "encounter",
      &["identity"],
      "routine",
      "Retain the latest visible encounter",
      "An unseen arrival is not an encounter",
    ),
    ("river", "Learn a Routine") => (
      "routine",
      &["encounter"],
      "punctuality",
      "Two positive services support an expectation",
      "Two sightings in one service count once",
    ),
    ("river", "Notice an Absence") => (
      "absence",
      &["encounter"],
      "cause,emotion",
      "Complete watched service without the known person",
      "One gap leaves nonappearance uncertain",
    ),
    ("river", "Wonder What Happened") => (
      "unanswered",
      &["routine", "absence"],
      "cause,emotion",
      "Retain the first missed expected service",
      "A return visit cannot explain yesterday",
    ),
    ("river", "Revise an Expectation") => (
      "revision",
      &["routine", "absence"],
      "cause",
      "Covered misses erode support",
      "Unknown mornings do not count against it",
    ),
    ("river", "Time of Her Own") => (
      "personal-time",
      &[],
      "obligation",
      "Allow activity without a viewer",
      "A camera does not create free time",
    ),
    ("river", "Make and Reconsider an Intention") => (
      "intention",
      &["personal-time", "prediction"],
      "completion",
      "Reconsider a plan when duty calls",
      "A plan is not a completed trip",
    ),
    _ => {
      return Err(Diagnostic::new(
        "evidence.missing",
        "unreviewed fixture definition",
        definition.name,
      ));
    }
  };
  Ok(Contract { definition, scope, effect, needs, excludes, example, counterexample })
}
fn corpus() -> Result<Vec<Contract>> {
  let mut river = river::regular();
  let root = river.pop().ok_or("missing river root")?;
  if root.name != "Evening Drift" || root.parts.len() != river.len() {
    return Err("invalid river root".into());
  }
  let mut all = river
    .into_iter()
    .map(|d| contract("river", d))
    .chain(
      [village::crystal(), village::door(), village::potion(), village::blacksmith()]
        .into_iter()
        .map(|d| contract("village", d)),
    )
    .collect::<Result<Vec<_>>>()?;
  all.sort_by_key(|c| c.effect);
  if all.windows(2).any(|p| p[0].effect == p[1].effect) {
    return Err("duplicate effect".into());
  }
  Ok(all)
}
fn row<const N: usize>(pairs: [(&str, &str); N]) -> Row {
  pairs.into_iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect()
}
fn states(values: &[State<'_>]) -> String {
  values
    .iter()
    .map(|v| match v {
      State::Component(role, name) => format!("{role}.{name}"),
      State::Resource(name) => format!("world.{name}"),
    })
    .collect::<Vec<_>>()
    .join(",")
}
impl Contract {
  fn card(&self) -> Result<Row> {
    let d = &self.definition;
    let mut limits = Vec::new();
    for p in &d.parameters {
      let Domain::Range(lo, hi) = p.domain else {
        return Err("unreviewed parameter domain".into());
      };
      limits.push(format!("{}:{lo}..{hi}", p.name));
    }
    Ok(row([
      ("revision", "design-1"),
      ("scope", self.scope),
      ("name", d.name),
      ("intent", d.intent),
      ("effect", self.effect),
      ("requires", &self.needs.join(",")),
      ("reads_required", &states(&d.requires)),
      ("provides", &states(&d.provides)),
      ("roles", &d.roles.join(",")),
      ("limits", &limits.join(",")),
      ("not_established", self.excludes),
      ("example", self.example),
      ("counterexample", self.counterexample),
      (
        "selection",
        if self.scope == "river" {
          "facet within regular only in this investigation"
        } else {
          "village candidate; check bindings and approvals"
        },
      ),
      (
        "evidence",
        if self.scope == "river" {
          "headless regular profile; not standalone"
        } else {
          "specialized village fixture; not arbitrary bindings"
        },
      ),
    ]))
  }
}
/// Produce code-free cards for the public fixture corpus only. No project,
/// decision text, source paths or caller strings enter this export.
pub fn cards() -> Result<Vec<Row>> {
  corpus()?.iter().map(Contract::card).collect()
}

/// Evidence requirements per computation. These facts neither select nor run a backend.
pub fn execution() -> Vec<Row> {
  let facts = [
    (
      "max-health",
      "grant and consume",
      "authoritative",
      "exact ordered integers",
      "one pickup",
      "owner state",
      "atomic in tick",
      "reject both",
      "native,wasm",
    ),
    (
      "max-health",
      "flash",
      "presentation",
      "visual tolerance unspecified",
      "one event",
      "completed observation",
      "after commit",
      "omit flash",
      "no measured renderer",
    ),
    (
      "absence",
      "accumulate coverage",
      "authoritative",
      "exact ordered samples",
      "one watch",
      "owner state",
      "before publication",
      "reject invalid input",
      "native,wasm within regular",
    ),
  ];
  let missing = "reviewed equivalent, device limits, parallel dependencies, memory pattern, transfer bytes, latency budget, recovery and measured end-to-end cost";
  facts
    .into_iter()
    .map(|(effect, task, authority, numeric, count, residency, sync, failure, targets)| {
      row([
        ("effect", effect),
        ("computation", task),
        ("authority", authority),
        ("numerics", numeric),
        ("cardinality", count),
        ("residency", residency),
        ("synchronization", sync),
        ("failure", failure),
        ("targets", targets),
        ("gpu", "unsupported"),
        ("missing", missing),
      ])
    })
    .collect()
}
fn invalid(field: &str) -> Diagnostic {
  Diagnostic::new("request.invalid", "invalid design field", field)
}
fn token(value: &str) -> bool {
  (1..=40).contains(&value.len())
    && value.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
fn visit<'a>(
  key: &str,
  available: &BTreeMap<Text, &'a Contract>,
  parts: &mut Vec<&'a Contract>,
  active: &mut BTreeSet<Text>,
) -> bool {
  let Some(&c) = available.get(key) else { return false };
  if parts.iter().any(|p| p.effect == key) {
    return true;
  }
  if !active.insert(c.effect) {
    return false;
  }
  if !c.needs.iter().all(|dep| visit(dep, available, parts, active)) {
    return false;
  }
  active.remove(key);
  parts.push(c);
  true
}

/// Check an agent's proposed decomposition, never infer acceptance from text.
/// Inputs and bounds are specified in PROTOCOL.md. Rebuild on every request.
pub fn review(args: &Row) -> Result<Vec<Row>> {
  assess(args, &corpus()?)
}
fn assess(args: &Row, all: &[Contract]) -> Result<Vec<Row>> {
  for key in args.keys() {
    if !matches!(key.as_str(), "intent" | "effects" | "budget" | "alternative" | "target") {
      return Err(invalid(key));
    }
  }
  let get = |key: &str| args.get(key).map(String::as_str);
  let intent = get("intent").ok_or_else(|| invalid("intent"))?;
  if intent.trim().is_empty() || intent.len() > 512 || intent.chars().any(char::is_control) {
    return Err(invalid("intent"));
  }
  let effects = get("effects").ok_or_else(|| invalid("effects"))?;
  if effects.len() > 327 {
    return Err(invalid("effects"));
  }
  let budget = get("budget")
    .unwrap_or("20")
    .parse::<usize>()
    .ok()
    .filter(|n| (1..=20).contains(n))
    .ok_or_else(|| invalid("budget"))?;
  let target = get("target").unwrap_or("native");
  if !matches!(target, "native" | "wasm" | "gpu") {
    return Err(invalid("target"));
  }
  let mut requested = BTreeSet::new();
  for key in effects.split(',') {
    if !token(key) || !requested.insert(key) || requested.len() > 8 {
      return Err(invalid("effects"));
    }
  }
  let alternative = get("alternative");
  if let Some(alt) = alternative
    && (!token(alt) || requested.contains(alt) || requested.len() != 1)
  {
    return Err(invalid("alternative"));
  }
  let incomplete = budget < all.len();
  let available = all.iter().take(budget).map(|c| (c.effect, c)).collect::<BTreeMap<_, _>>();
  let mut output = vec![row([
    ("intent", intent),
    ("target", target),
    ("interpretation", "proposed"),
    ("search", if incomplete { "incomplete" } else { "complete within design-1" }),
    ("authority", "none"),
  ])];
  let mut selected = Vec::new();
  for &key in requested.iter().chain(alternative.iter()) {
    let mut parts = Vec::new();
    let covered = visit(key, &available, &mut parts, &mut BTreeSet::new());
    let blockers = available
      .values()
      .filter(|c| c.excludes.split(',').any(|v| v == key))
      .map(|c| c.effect)
      .collect::<Vec<_>>();
    let status = if !covered && incomplete {
      "incomplete"
    } else if !available.contains_key(key) {
      "missing-within-scope"
    } else if !covered {
      "missing-evidence"
    } else if target == "gpu" {
      "unsupported"
    } else if parts.len() > 1 {
      "composition-candidate"
    } else if parts[0]
      .definition
      .parameters
      .iter()
      .any(|p| matches!(p.domain,Domain::Range(a,b) if a!=b))
    {
      "configuration-candidate"
    } else {
      "reference-candidate"
    };
    let mut r = row([
      ("effect", key),
      ("status", status),
      ("not_entailed_by", &blockers.join(",")),
      ("role", if Some(key) == alternative { "alternative" } else { "requested" }),
    ]);
    if covered {
      r.insert("parts".into(), parts.iter().map(|c| c.effect).collect::<Vec<_>>().join(","));
      if alternative.is_none() {
        for c in parts {
          if !selected.contains(&c.effect) {
            selected.push(c.effect);
          }
        }
      }
    } else if alternative.is_none() && status == "missing-within-scope" {
      r.insert(
        "next".into(),
        "propose a local effect contract; check primitive reuse before new code".into(),
      );
    }
    output.push(r);
  }
  if let Some(alt) = alternative {
    let describe = |key: &str| {
      if let Some(c) = available.get(key) {
        return c.example.to_owned();
      }
      if let Some(c) = available.get(effects)
        && c.excludes.split(',').eq([key])
      {
        return format!("{} (not provided by {})", c.counterexample, c.definition.name);
      }
      format!("{key} (not established)")
    };
    output.push(row([
      ("status", "ambiguous"),
      ("question", &format!("Which outcome matters: {} or {}?", describe(effects), describe(alt))),
      ("why", "These interpretations change required effects; neither is accepted."),
      ("recommendation", "Keep the alternatives separate until the author chooses."),
    ]));
  } else if !selected.is_empty() || !incomplete {
    let scopes = selected.iter().map(|key| available[key].scope).collect::<BTreeSet<_>>();
    let gaps = output
      .iter()
      .skip(1)
      .filter(|r| r["status"] == "missing-within-scope")
      .map(|r| r["effect"].as_str())
      .collect::<Vec<_>>()
      .join(",");
    let complete = output.iter().skip(1).all(|r| r["status"].ends_with("-candidate"));
    output.push(row([
      ("proposal", &format!("local-{}", requested.into_iter().collect::<Vec<_>>().join("-and-"))),
      ("reuse", &selected.join(",")),
      ("needs_contract", &gaps),
      (
        "status",
        if scopes.len() > 1 {
          "unverified-combination"
        } else if !complete || incomplete {
          "partial"
        } else {
          "candidate"
        },
      ),
      ("pending", "bindings, ordering, failure, evidence, budgets and human review"),
    ]));
  }
  Ok(output)
}

#[cfg(test)]
mod tests {
  use super::*;
  fn request(effect: &str) -> Row {
    row([("intent", "A proposed effect"), ("effects", effect)])
  }
  #[test]
  fn counterexamples_and_limits_travel_without_sources() {
    let packet = cards().unwrap();
    assert_eq!(packet.len(), 20);
    let bytes: usize = packet.iter().flat_map(|c| c.iter()).map(|(k, v)| k.len() + v.len()).sum();
    assert!(bytes < 16384);
    for c in &packet {
      assert!(!c["counterexample"].is_empty());
      assert!(
        !c.values().any(|v| v.contains(".rs") || v.contains("include!") || v.contains(".legion"))
      );
      assert!(review(&request(&c["effect"])).unwrap()[1]["status"].ends_with("-candidate"));
    }
    let pickup = packet.iter().find(|x| x["effect"] == "max-health").unwrap();
    assert_eq!(pickup["limits"], "amount:1..100");
    assert_eq!(pickup["not_established"], "heal");
    let ops = execution();
    assert_eq!(ops[0]["effect"], ops[1]["effect"]);
    assert_ne!(ops[0]["authority"], ops[1]["authority"]);
    assert!(ops.iter().all(|r| r["gpu"] == "unsupported"));
  }
  #[test]
  fn missing_is_not_incomplete_or_unproven() {
    let mut all = corpus().unwrap();
    let q = request("unanswered");
    let expected = assess(&q, &all).unwrap();
    all.reverse();
    assert_eq!(assess(&q, &all).unwrap(), expected);
    all.retain(|c| c.effect != "absence");
    assert_eq!(assess(&q, &all).unwrap()[1]["status"], "missing-evidence");
    assert_eq!(assess(&request("absence"), &all).unwrap()[1]["status"], "missing-within-scope");
    let mut fork = request("max-health");
    fork.insert("alternative".into(), "heal".into());
    let result = review(&fork).unwrap();
    assert!(result[3]["question"].contains("13/20"));
    assert!(!result.iter().any(|r| r.contains_key("proposal")));
    let mut short = q;
    short.insert("budget".into(), "1".into());
    assert_eq!(review(&short).unwrap()[1]["status"], "incomplete");
    assert_eq!(review(&short).unwrap().len(), 2);
    let mut wrong = request("permanent");
    wrong.insert("intent".into(), "Haste".into());
    assert_eq!(review(&wrong).unwrap()[1]["not_entailed_by"], "refresh");
    assert_eq!(review(&request("absence,emotion")).unwrap().last().unwrap()["status"], "partial");
    assert_eq!(
      review(&request("absence,repair")).unwrap().last().unwrap()["status"],
      "unverified-combination"
    );
  }
  #[test]
  fn exact_bounds_and_recovery() {
    let mut q = request("max-health");
    q.insert("intent".into(), "a".repeat(512));
    assert!(review(&q).is_ok());
    for (key, value) in [
      ("intent", " "),
      ("intent", "a\nb"),
      ("effects", "a,a"),
      ("effects", "a,b,c,d,e,f,g,h,i"),
      ("effects", ""),
      ("effects", "A"),
      ("budget", "0"),
      ("budget", "21"),
      ("target", "cuda"),
      ("alternative", "max-health"),
    ] {
      let mut bad = q.clone();
      bad.insert(key.into(), value.into());
      assert_eq!(review(&bad), Err(invalid(key)));
    }
    let start = std::time::Instant::now();
    for _ in 0..1000 {
      assert_eq!(review(&q).unwrap()[1]["status"], "configuration-candidate");
    }
    assert!(start.elapsed() < std::time::Duration::from_secs(5));
  }
}
