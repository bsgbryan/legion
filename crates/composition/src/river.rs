// SPDX-License-Identifier: MIT OR Apache-2.0
//! Headless river fixture, extending Legion's in-memory examples. Original
//! AI-assisted work under Bryan Maynard's direction, from the Evening Drift
//! design by Mira (ChatGPT) in MIRA.md. No village or manifest bindings.
//!
//! The parts describe facets of one captain, not separately scheduled jobs.
//! Native phases share those facets. One work unit is one phase dispatch;
//! the alias adds no persistent bytes beyond the caller-owned `River` instance.
//! Slot counts are logical limits, not a layout estimate for that instance.

use super::{
  Action, Behavior, Binding, Composition, Cost, Domain, Environment, Failure, Instance, Parameter,
  Part, Rule, State, Support, Trigger, Value,
};

const WORLD: State<'static> = State::Resource("river");
const BOAT: State<'static> = State::Resource("boat");
const PLACES: State<'static> = State::Component("person", "places");
const NOTICE: State<'static> = State::Component("person", "notice");
const MEMORIES: State<'static> = State::Component("person", "memories");
const EXPECTATIONS: State<'static> = State::Component("person", "expectations");
const ATTACHMENT: State<'static> = State::Component("person", "attachment");
const ACCOUNT: State<'static> = State::Component("person", "account");
const QUESTION: State<'static> = State::Component("person", "question");
const INQUIRY: State<'static> = State::Component("person", "investigation");
const TIME: State<'static> = State::Component("person", "own time");
const INTENTION: State<'static> = State::Component("person", "intention");
const ACTIVITY: State<'static> = State::Component("person", "activity");

fn limit(name: &'static str, slots: i64) -> Parameter<'static> {
  Parameter { name, domain: Domain::Range(slots, slots), default: None }
}

fn facet(
  name: &'static str,
  intent: &'static str,
  requires: &[State<'static>],
  provides: State<'static>,
  parameters: Vec<Parameter<'static>>,
) -> Composition<'static> {
  Composition {
    name,
    intent,
    roles: vec!["person"],
    requires: requires.to_vec(),
    provides: vec![provides],
    parameters,
    ..Composition::default()
  }
}

fn phase(
  name: &'static str,
  after: Vec<&'static str>,
  arguments: Vec<&'static str>,
  reads: Vec<State<'static>>,
  writes: Vec<State<'static>>,
) -> Rule<'static> {
  Rule {
    name,
    after,
    trigger: Trigger::Tick,
    failure: Failure::Conditional,
    behavior: Behavior::Native(Action { name, arguments, reads, writes, emits: vec![] }),
  }
}

/// Build the local definitions. Disabling attachment removes its provider and
/// every access to it; it does not shrink the other facets or skip a phase.
pub fn definitions(attachment: bool) -> Vec<Composition<'static>> {
  selected(attachment, false)
}

/// Select the three testimony facets together. These are views of one bounded slot.
pub fn selected(attachment: bool, curious: bool) -> Vec<Composition<'static>> {
  build(attachment, curious, false)
}
/// Select one routine alongside testimony and attachment.
pub fn regular() -> Vec<Composition<'static>> {
  build(true, true, true)
}
const SOCIAL: [State<'static>; 6] = [
  State::Component("person", "identity"),
  State::Component("person", "encounter"),
  State::Component("person", "routine"),
  State::Component("person", "coverage"),
  State::Component("person", "unanswered"),
  State::Component("person", "revision"),
];
fn build(attachment: bool, curious: bool, dock: bool) -> Vec<Composition<'static>> {
  let mut defs = vec![
    facet(
      "Know a Place",
      "Recognize a place from local knowledge, not a viewer's camera",
      &[],
      PLACES,
      vec![limit("places", 16)],
    ),
    facet(
      "Notice Something",
      "Notice visible light unless listening to speech in an accepted exchange",
      &[PLACES, WORLD],
      NOTICE,
      vec![],
    ),
    facet(
      "Remember an Experience",
      "Retain bounded experiences from what was noticed",
      &[NOTICE],
      MEMORIES,
      vec![limit("memories", 8)],
    ),
    facet(
      "Expect Something",
      "Form revisable expectations from experience",
      &[MEMORIES],
      EXPECTATIONS,
      vec![limit("expectations", 8)],
    ),
  ];
  let mut preferences = vec![TIME, EXPECTATIONS];
  let mut learned = vec![PLACES, NOTICE, MEMORIES, EXPECTATIONS];
  if attachment {
    defs.push(facet(
      "Develop an Attachment",
      "Let experience with a place affect preference",
      &[PLACES, MEMORIES],
      ATTACHMENT,
      vec![],
    ));
    preferences.push(ATTACHMENT);
    learned.push(ATTACHMENT);
  }
  if curious {
    defs.extend([
      facet(
        "Receive an Account",
        "Hear a claim, never a personal memory",
        &[WORLD],
        ACCOUNT,
        vec![limit("accounts", 1)],
      ),
      facet(
        "Wonder About Something",
        "Keep one fresh question",
        &[ACCOUNT],
        QUESTION,
        vec![limit("freshness", 24)],
      ),
      facet(
        "Investigate a Question",
        "Guide exploration until personal evidence answers",
        &[QUESTION, NOTICE],
        INQUIRY,
        vec![],
      ),
    ]);
    preferences.push(INQUIRY);
  }
  if dock {
    let [identity, encounter, routine, coverage, unanswered, revision] = SOCIAL;
    defs.extend([
      facet(
        "Recognize Someone",
        "Match a durable individual",
        &[WORLD],
        identity,
        vec![limit("people", 1)],
      ),
      facet(
        "Remember an Encounter",
        "Retain the latest firsthand sighting",
        &[identity, NOTICE],
        encounter,
        vec![],
      ),
      facet(
        "Learn a Routine",
        "Require distinct services",
        &[encounter],
        routine,
        vec![limit("threshold", 2)],
      ),
      facet(
        "Notice an Absence",
        "Require continuous coverage",
        &[encounter, BOAT, WORLD],
        coverage,
        vec![],
      ),
      facet(
        "Wonder What Happened",
        "Keep the first unexplained absence",
        &[routine, coverage],
        unanswered,
        vec![],
      ),
      facet(
        "Revise an Expectation",
        "Bound the influence of old evidence",
        &[routine, coverage],
        revision,
        vec![limit("ceiling", 3)],
      ),
    ]);
  }
  defs.push(facet(
    "Time of Her Own",
    "Allow a personal activity without an audience or reward",
    &[],
    TIME,
    vec![limit("activities", 1)],
  ));
  defs.push(facet(
    "Make and Reconsider an Intention",
    "Reconsider a plan as evidence or duties change",
    &preferences,
    INTENTION,
    vec![limit("intentions", 1)],
  ));

  let parts = defs
    .iter()
    .map(|d| Part {
      name: d.name,
      target: d.name,
      roles: vec![("person", "person")],
      arguments: d.parameters.iter().map(|p| (p.name, Binding::From(p.name))).collect(),
      ..Part::default()
    })
    .collect();
  let parameters = defs.iter().flat_map(|d| d.parameters.iter().cloned()).collect();
  let mut requires = learned.clone();
  requires.extend([WORLD, BOAT, TIME, INTENTION]);
  if curious {
    requires.extend([ACCOUNT, QUESTION, INQUIRY]);
  }
  if dock {
    requires.extend(SOCIAL);
  }
  let mut sense = learned.clone();
  sense.extend([WORLD, BOAT]);
  let mut decide = requires.clone();
  decide.push(ACTIVITY);
  let mut input = vec![WORLD];
  let mut delivery = vec![WORLD, NOTICE];
  let mut delivered = vec![NOTICE];
  if curious {
    input.extend([ACCOUNT, QUESTION]);
    sense.extend([QUESTION, INQUIRY]);
    learned.extend([QUESTION, INQUIRY]);
    delivery.push(ACCOUNT);
    delivered.push(ACCOUNT);
  }
  let mut writes = vec![INTENTION, ACTIVITY, BOAT];
  let mut args = vec!["intentions", "activities"];
  if dock {
    writes.extend(SOCIAL);
    args.extend(["people", "threshold", "ceiling"]);
  }
  defs.push(Composition {
    name: "Evening Drift",
    intent: "Choose, interrupt or finish a drift in response to conditions",
    roles: vec!["person"],
    parameters,
    parts,
    requires,
    provides: vec![ACTIVITY],
    rules: vec![
      phase(
        "Input",
        vec![],
        if curious { vec!["freshness"] } else { vec![] },
        input.clone(),
        input,
      ),
      phase("Sense", vec!["Input"], vec!["places", "memories", "expectations"], sense, learned),
      phase(
        "Deliver",
        vec!["Sense"],
        if curious { vec!["accounts"] } else { vec![] },
        delivery,
        delivered,
      ),
      phase("Decide", vec!["Deliver"], args, decide, writes),
    ],
    cost: Cost { work: 4, bytes: 0 },
    ..Composition::default()
  });
  defs
}

/// Concrete fixture bindings. `captain` is a local participant, not a durable ID.
pub fn instance() -> Instance<'static> {
  selection(false)
}

/// Bind the closed account capacity and freshness budget only for RIV2.
pub fn selection(curious: bool) -> Instance<'static> {
  let mut root = Instance {
    name: "river",
    target: "Evening Drift",
    roles: vec![("person", "captain")],
    values: vec![
      ("places", Value::Number(16)),
      ("memories", Value::Number(8)),
      ("expectations", Value::Number(8)),
      ("intentions", Value::Number(1)),
      ("activities", Value::Number(1)),
    ],
  };
  if curious {
    root.values.extend([("accounts", Value::Number(1)), ("freshness", Value::Number(24))]);
  }
  root
}

/// Closed one-person bindings for the regular profile.
pub fn regular_instance() -> Instance<'static> {
  let mut root = selection(true);
  root.values.extend([
    ("people", Value::Number(1)),
    ("threshold", Value::Number(2)),
    ("ceiling", Value::Number(3)),
  ]);
  root
}

/// Host facts for Composition validation, not permission to run arbitrary actions.
pub fn environment() -> Environment<'static> {
  Environment {
    available: vec![WORLD, BOAT],
    budget: Cost { work: 4, bytes: 0 },
    support: ["Input", "Sense", "Deliver", "Decide"]
      .into_iter()
      .map(|name| Support { actions: vec![name], failure: Failure::Conditional })
      .collect(),
    ..Environment::default()
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::validate;

  #[test]
  fn routine_limits_and_writes_are_explicit() {
    let mut defs = regular();
    defs.reverse();
    let mut root = regular_instance();
    let plan = validate(&defs, &[], &root, &environment()).unwrap();
    assert_eq!(plan.root.children.len(), 16);
    assert!(plan.root.definition.rules[3].behavior.actions()[0].writes.ends_with(&SOCIAL));
    root.values.last_mut().unwrap().1 = Value::Number(4);
    assert!(validate(&defs, &[], &root, &environment()).is_err());
  }
  #[test]
  fn phases_and_limits_survive_definition_permutation() {
    for enabled in [false, true] {
      let mut defs = definitions(enabled);
      defs.reverse();
      let plan = validate(&defs, &[], &instance(), &environment()).unwrap();
      assert_eq!(plan.order, ["river/Input", "river/Sense", "river/Deliver", "river/Decide"]);
      assert_eq!(plan.cost, Cost { bytes: 0, work: 4 });
      assert_eq!(plan.root.children.len(), if enabled { 7 } else { 6 });
      for child in &plan.root.children {
        assert_eq!(child.roles["person"], "captain");
        for (key, value) in &child.values {
          assert_eq!(*value, plan.root.values[key]);
        }
      }
      assert_eq!(plan.root.definition.requires.contains(&ATTACHMENT), enabled);
      assert_eq!(
        plan.root.definition.rules[3].behavior.actions()[0].reads.contains(&ATTACHMENT),
        enabled
      );
    }
  }

  #[test]
  fn an_account_is_not_an_attachment() {
    for attachment in [false, true] {
      let mut defs = selected(attachment, true);
      defs.reverse();
      let mut root = selection(true);
      let plan = validate(&defs, &[], &root, &environment()).unwrap();
      assert_eq!(plan.root.children.len(), 9 + usize::from(attachment));
      let phases = &plan.root.definition.rules;
      assert!(phases[2].behavior.actions()[0].writes.contains(&ACCOUNT));
      assert!(!phases[2].behavior.actions()[0].writes.contains(&MEMORIES));
      assert!(phases[3].behavior.actions()[0].reads.contains(&INQUIRY));
      for (key, bad) in [("freshness", 25), ("accounts", 2)] {
        root.values.iter_mut().find(|v| v.0 == key).unwrap().1 = Value::Number(bad);
        assert_eq!(
          validate(&defs, &[], &root, &environment()).unwrap_err(),
          crate::error("river", "invalid value", key)
        );
        root = selection(true);
      }
    }
  }

  #[test]
  fn reject_wrong_capacity_budget_and_missing_support() {
    let defs = definitions(true);
    let mut root = instance();
    for (key, value) in root.values.clone() {
      let Value::Number(n) = value else { panic!() };
      for bad in [n - 1, n + 1] {
        root.values.iter_mut().find(|v| v.0 == key).unwrap().1 = Value::Number(bad);
        let err = validate(&defs, &[], &root, &environment()).unwrap_err();
        assert_eq!(err, crate::error("river", "invalid value", key));
      }
      root = instance();
    }
    let mut env = environment();
    env.budget.work = 3;
    assert_eq!(
      validate(&defs, &[], &root, &env).unwrap_err(),
      crate::error("river", "budget exceeded", "work")
    );
    env.budget.work = 4;
    env.support.pop();
    assert_eq!(
      validate(&defs, &[], &root, &env).unwrap_err(),
      crate::error("river/Decide", "unsupported action group", "Conditional")
    );
  }
}
