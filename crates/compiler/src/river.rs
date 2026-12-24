// SPDX-License-Identifier: MIT OR Apache-2.0
//! Static selection for Bryan Maynard's headless river example. Original
//! AI-assisted extension of Legion's compiler and verification fixtures.
//! Only built-in definitions reach lowering; no paths, plugins or project Rust.

use legion_authoring::composition::{
  Behavior, Diagnostic, Plan, State, Trigger, Value, river, validate,
};

const REGULAR: &str = "// SPDX-License-Identifier: MIT OR Apache-2.0\n\
  /// Service evidence alongside testimony.\n\
  pub type Captain = legion_gameplay::river::dock::Regular<true>;\n";
const FULL: &str = "// SPDX-License-Identifier: MIT OR Apache-2.0\n\
  /// Headless captain with learned attachment.\n\
  pub type Captain = legion_gameplay::river::River<true>;\n";
const REDUCED: &str = "// SPDX-License-Identifier: MIT OR Apache-2.0\n\
  /// Headless captain without learned attachment.\n\
  pub type Captain = legion_gameplay::river::River<false>;\n";

const CURIOUS: &str = "// SPDX-License-Identifier: MIT OR Apache-2.0\n\
  /// Testimony and attachment.\n\
  pub type Captain = legion_gameplay::river::curiosity::Curious<true>;\n";
const EXPLORER: &str = "// SPDX-License-Identifier: MIT OR Apache-2.0\n\
  /// Testimony without attachment.\n\
  pub type Captain = legion_gameplay::river::curiosity::Curious<false>;\n";

fn reject(reason: &'static str, subject: &str) -> Diagnostic {
  Diagnostic { path: "river".into(), reason, subject: subject.into() }
}

/// Return complete, deterministic `include!` source for `full`, `no_attachment`, `curious`, `explorer`, `regular`
/// or `omitted`. The last selects no graph, storage or gameplay reference.
/// Unknown profiles and unsupported bindings fail before any source is returned.
pub fn emit(profile: &str) -> Result<&'static str, Diagnostic> {
  let (attachment, curious) = match profile {
    "regular" => (true, true),
    "full" => (true, false),
    "curious" => (true, true),
    "explorer" => (false, true),
    "no_attachment" => (false, false),
    "omitted" => return Ok(""),
    _ => return Err(reject("unknown river profile", profile)),
  };
  let dock = profile == "regular";
  let definitions = if dock { river::regular() } else { river::selected(attachment, curious) };
  let root = if dock { river::regular_instance() } else { river::selection(curious) };
  let plan = validate(&definitions, &[], &root, &river::environment())?;
  lower(&plan, attachment, curious, dock)
}

// Validation checks internal consistency. A valid Composition can still ask
// for a shape that none of the compiled river types implements.
fn lower(
  plan: &Plan<'_>,
  attachment: bool,
  curious: bool,
  dock: bool,
) -> Result<&'static str, Diagnostic> {
  let root = &plan.root;
  if plan.order != ["river/Input", "river/Sense", "river/Deliver", "river/Decide"]
    || plan.cost.work != 4
    || plan.cost.bytes != 0
  {
    return Err(reject("unsupported river schedule", root.definition.name));
  }
  let phases: [(&str, &[&str]); 4] = [
    ("Input", if curious { &["freshness"] } else { &[] }),
    ("Sense", &["places", "memories", "expectations"]),
    ("Deliver", if curious { &["accounts"] } else { &[] }),
    (
      "Decide",
      if dock {
        &["intentions", "activities", "people", "threshold", "ceiling"]
      } else {
        &["intentions", "activities"]
      },
    ),
  ];
  for (name, arguments) in phases {
    let Some(rule) = root.definition.rules.iter().find(|rule| rule.name == name) else {
      return Err(reject("missing river phase", name));
    };
    if rule.trigger != Trigger::Tick
      || !matches!(&rule.behavior, Behavior::Native(action)
      if action.name == name && action.arguments == arguments)
    {
      return Err(reject("unsupported river action", name));
    }
  }
  let mut expected = vec![
    ("Know a Place", Some(("places", 16))),
    ("Notice Something", None),
    ("Remember an Experience", Some(("memories", 8))),
    ("Expect Something", Some(("expectations", 8))),
  ];
  if attachment {
    expected.push(("Develop an Attachment", None));
  }
  if curious {
    expected.extend([
      ("Receive an Account", Some(("accounts", 1))),
      ("Wonder About Something", Some(("freshness", 24))),
      ("Investigate a Question", None),
    ]);
  }
  if dock {
    expected.extend([
      ("Recognize Someone", Some(("people", 1))),
      ("Remember an Encounter", None),
      ("Learn a Routine", Some(("threshold", 2))),
      ("Notice an Absence", None),
      ("Wonder What Happened", None),
      ("Revise an Expectation", Some(("ceiling", 3))),
    ]);
  }
  expected.extend([
    ("Time of Her Own", Some(("activities", 1))),
    ("Make and Reconsider an Intention", Some(("intentions", 1))),
  ]);
  if root.definition.name != "Evening Drift"
    || root.children.len() != expected.len()
    || root.values.len()
      != if dock {
        10
      } else if curious {
        7
      } else {
        5
      }
    || root.roles.get("person") != Some(&"captain")
  {
    return Err(reject("unsupported river root", root.definition.name));
  }
  for (child, (name, limit)) in root.children.iter().zip(expected) {
    if child.definition.name != name
      || child.roles != root.roles
      || !child.children.is_empty()
      || child.values.len() != usize::from(limit.is_some())
    {
      return Err(reject("unsupported river part", name));
    }
    if let Some((key, n)) = limit
      && (child.values.get(key) != Some(&Value::Number(n))
        || root.values.get(key) != child.values.get(key))
    {
      return Err(reject("unsupported river limit", key));
    }
  }
  let selected = root.definition.requires.contains(&State::Component("person", "attachment"));
  let canonical = if dock { river::regular() } else { river::selected(attachment, curious) };
  if canonical.last() != Some(root.definition)
    || root.children.iter().zip(&canonical).any(|(part, def)| part.definition != def)
  {
    return Err(reject("unsupported river contract", root.definition.name));
  }
  match (attachment, selected) {
    (true, true) if dock => Ok(REGULAR),
    (true, true) => Ok(if curious { CURIOUS } else { FULL }),
    (false, false) => Ok(if curious { EXPLORER } else { REDUCED }),
    _ => Err(reject("inconsistent river selection", "attachment")),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn exact_alias_or_nothing_across_repeated_builds() {
    for _ in 0..128 {
      for (profile, flag) in [("full", "true"), ("no_attachment", "false")] {
        let source = emit(profile).unwrap();
        assert!(source.len() <= 160);
        assert_eq!(
          source.lines().filter(|line| !line.starts_with("//")).collect::<Vec<_>>(),
          [format!("pub type Captain = legion_gameplay::river::River<{flag}>;")]
        );
        assert_eq!(source.as_bytes(), emit(profile).unwrap().as_bytes());
      }
      assert_eq!(emit("omitted"), Ok(""));
    }
  }

  #[test]
  fn routine_requires_exact_evidence_contract() {
    assert_eq!(emit("regular"), Ok(REGULAR));
    let mut defs = river::regular();
    defs.iter_mut().find(|d| d.name == "Notice an Absence").unwrap().requires.pop();
    let plan = validate(&defs, &[], &river::regular_instance(), &river::environment()).unwrap();
    assert_eq!(
      lower(&plan, true, true, true),
      Err(reject("unsupported river contract", "Evening Drift"))
    );
  }
  #[test]
  fn curiosity_needs_the_reviewed_access_contract() {
    assert_eq!(emit("curious"), Ok(CURIOUS));
    assert_eq!(emit("explorer"), Ok(EXPLORER));
    let mut defs = river::selected(true, true);
    let Behavior::Native(deliver) = &mut defs.last_mut().unwrap().rules[2].behavior else {
      panic!()
    };
    deliver.writes.pop();
    let plan = validate(&defs, &[], &river::selection(true), &river::environment()).unwrap();
    assert_eq!(
      lower(&plan, true, true, false),
      Err(reject("unsupported river contract", "Evening Drift"))
    );
  }

  #[test]
  fn no_fallback_or_source_injection() {
    for invalid in ["", "FULL", "full ", "full; panic!()", "../omitted"] {
      assert_eq!(emit(invalid), Err(reject("unknown river profile", invalid)));
    }
  }

  #[test]
  fn phase_labels_do_not_authorize_swapped_native_actions() {
    let mut defs = river::definitions(true);
    let rules = &mut defs.iter_mut().find(|d| d.name == "Evening Drift").unwrap().rules;
    let (first, rest) = rules.split_at_mut(1);
    std::mem::swap(&mut first[0].behavior, &mut rest[0].behavior);
    let plan = validate(&defs, &[], &river::instance(), &river::environment()).unwrap();
    assert_eq!(lower(&plan, true, false, false), Err(reject("unsupported river action", "Input")));
  }

  #[test]
  fn validation_alone_cannot_select_a_different_implementation() {
    let defs = river::definitions(true);
    let mut instance = river::instance();
    let plan = validate(&defs, &[], &instance, &river::environment()).unwrap();
    assert_eq!(
      lower(&plan, false, false, false),
      Err(reject("unsupported river root", "Evening Drift"))
    );
    instance.roles[0].1 = "another person";
    let rebound = validate(&defs, &[], &instance, &river::environment()).unwrap();
    assert_eq!(
      lower(&rebound, true, false, false),
      Err(reject("unsupported river root", "Evening Drift"))
    );
  }
}
