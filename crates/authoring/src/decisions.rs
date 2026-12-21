// SPDX-License-Identifier: MIT OR Apache-2.0

//! Reviewable intent and accepted field decisions, not prompts or transcripts.
//! Store only public summaries; syntax validation cannot detect private prose.
//!
//! Empty text means no decisions. Otherwise start with `decisions 1`, followed
//! by zero or more records, LF-separated with an optional final LF. Each record
//! has nine literal tab-separated columns, in order: `id`, `module`, `section`,
//! `field`, `value`, `rationale`, `example`, `provenance`, `supersedes`.
//! Columns are nonempty UTF-8 without controls or outer whitespace. IDs match
//! `[A-Za-z0-9_-]+` except `-`, reserved for no predecessor. Module is an exact
//! source map key. Section (without brackets), dotted field and scalar use
//! canonical Composition source spelling. No comments, continuations or extra
//! columns. Maximum 1 MiB and 16,384 decisions per history.

#![deny(warnings, missing_docs)]

use std::collections::{BTreeMap, BTreeSet};
use legion_composition::source::Document;

/// Separate agreed intent from ideas still awaiting a decision.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Intent {
  /// Explicit outcomes requested by the author.
  pub requirements: Vec<String>,
  /// Existing project conventions relevant to these outcomes.
  pub conventions: Vec<String>,
  /// Defaults explicitly accepted for this work.
  pub defaults: Vec<String>,
  /// Proposed assumptions awaiting confirmation, not accepted defaults.
  pub assumptions: Vec<String>,
  /// Unresolved questions that could change the result.
  pub questions: Vec<String>,
}

impl Intent {
  /// Reject absent or blank requirements and any unresolved item.
  /// Readiness is not approval to edit the project.
  pub fn ready(&self) -> Result<(), &'static str> {
    if self.requirements.is_empty() || self.requirements.iter().any(|s| s.trim().is_empty()) {
      return Err("missing requirement");
    }
    if !self.assumptions.is_empty() { return Err("unresolved assumptions"); }
    if !self.questions.is_empty() { return Err("unresolved questions"); }
    Ok(())
  }
}

const COLUMNS: [&str; 9] = [
  "id", "module", "section", "field", "value", "rationale", "example", "provenance", "supersedes",
];

type Target<'a> = (&'a str, &'a str, &'a str);

#[derive(Default)]
struct Log<'a> {
  rows: Vec<[&'a str; 9]>,
  active: BTreeMap<Target<'a>, usize>,
}

// Round-trip one assignment to reject aliases, trailing comments and injected
// syntax without maintaining a second source grammar.
fn expected(section: &str, field: &str, value: &str) -> Result<Document, &'static str> {
  let source = format!("[{section}]\n{field}={value}");
  let doc = Document::parse("decision", &source).map_err(|_| "invalid decision assignment")?;
  if doc.canonical() != source || doc.get(section, field).is_none() {
    return Err("noncanonical decision assignment");
  }
  Ok(doc)
}

fn parse(text: &str) -> Result<Log<'_>, &'static str> {
  let mut log = Log::default();
  if text.is_empty() { return Ok(log); }
  if text.len() > 1 << 20 { return Err("decision byte limit"); }
  let mut lines = text.split_terminator('\n');
  if lines.next() != Some("decisions 1") { return Err("invalid decision header"); }
  let mut ids = BTreeSet::new();
  for line in lines {
    if log.rows.len() == 16_384 { return Err("decision record limit"); }
    let mut columns = line.split('\t');
    let row = COLUMNS.map(|_| columns.next().unwrap_or_default());
    if columns.next().is_some() || row.iter().any(|&s| {
      s.is_empty() || s.trim() != s || s.chars().any(char::is_control)
    }) {
      return Err("invalid decision columns");
    }
    let [id, module, section, field, value, _, _, _, previous] = row;
    if id == "-" || !id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')) {
      return Err("invalid decision id");
    }
    if !ids.insert(id) { return Err("duplicate decision id"); }
    expected(section, field, value)?;
    let target = (module, section, field);
    let predecessor = log.active.insert(target, log.rows.len());
    if previous != predecessor.map_or("-", |i| log.rows[i][0]) {
      return Err("invalid decision supersession");
    }
    log.rows.push(row);
  }
  Ok(log)
}

/// Return every accepted record in file order, including superseded records.
/// Keys are the nine documented column names; values retain source spelling.
/// Reject malformed records, reused IDs and forks: each replacement must name
/// the current decision for exactly the same module, section and field.
pub fn history(text: &str) -> Result<Vec<BTreeMap<String, String>>, &'static str> {
  Ok(parse(text)?.rows.into_iter().map(|row| {
    COLUMNS.into_iter().zip(row).map(|(k, v)| (k.into(), v.into())).collect()
  }).collect())
}

/// Validate the history and compare only active decisions to typed source values.
/// Missing modules, invalid referenced sources, missing fields and mismatches
/// block acceptance. Unreferenced modules are not parsed. No files are opened.
pub fn check(text: &str, files: &BTreeMap<String, String>) -> Result<(), &'static str> {
  let log = parse(text)?;
  // Sorted targets keep a single parsed module live, regardless of project size.
  let mut current: Option<(&str, Document)> = None;
  for ((module, section, field), index) in log.active {
    let doc = match &current {
      Some((name, doc)) if *name == module => doc,
      _ => {
        let source = files.get(module).ok_or("missing decision module")?;
        let parsed = Document::parse(module, source).map_err(|_| "invalid decision source")?;
        &current.insert((module, parsed)).1
      }
    };
    let actual = doc.get(section, field).ok_or("missing decision field")?;
    let wanted = expected(section, field, log.rows[index][4])?;
    if Some(actual) != wanted.get(section, field) { return Err("decision conflict"); }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  const FIRST: &str = "decisions 1\na\tscene\tvariant oak\tstats.hp\t2\tTwo hits\tOne hit leaves 1\tReview 7\t-";
  const NEXT: &str = "\nb\tscene\tvariant oak\tstats.hp\t3\tLonger fight\tTwo hits leave 1\tReview 8\ta";

  fn project(source: &str) -> BTreeMap<String, String> {
    BTreeMap::from([("scene".into(), source.into())])
  }

  #[test]
  fn intent_requires_resolution() {
    let mut intent = Intent::default();
    assert_eq!(intent.ready(), Err("missing requirement"));
    intent.requirements.push("  ".into());
    assert_eq!(intent.ready(), Err("missing requirement"));
    intent.requirements[0] = "Survive one hit".into();
    intent.assumptions.push("Damage is one".into());
    intent.questions.push("Can hits stack?".into());
    assert_eq!(intent.ready(), Err("unresolved assumptions"));
    intent.defaults.append(&mut intent.assumptions);
    assert_eq!(intent.ready(), Err("unresolved questions"));
    intent.questions.clear();
    assert_eq!(intent.ready(), Ok(()));
  }

  #[test]
  fn revisions_preserve_evidence_but_only_latest_binds() {
    let text = format!("{FIRST}{NEXT}\n");
    let rows = history(&text).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["rationale"], "Two hits");
    assert_eq!(rows[1]["example"], "Two hits leave 1");
    assert_eq!(rows[1]["provenance"], "Review 8");
    assert_eq!(rows[1]["supersedes"], rows[0]["id"]);
    let files = project("[variant oak]\r\nstats.hp = 03 # manual edit");
    assert_eq!(check(&text, &files), Ok(()));
    assert_eq!(check(FIRST, &files), Err("decision conflict"));
    assert_eq!(check(FIRST, &project("[variant oak]\nstats.hp=\"2\"")), Err("decision conflict"));
  }

  #[test]
  fn malformed_history_cannot_hide_behind_a_replacement() {
    assert_eq!(history(""), Ok(vec![]));
    assert_eq!(history("decisions 2"), Err("invalid decision header"));
    assert_eq!(history(&format!("{FIRST}\textra")), Err("invalid decision columns"));
    assert_eq!(history(&FIRST.replace("Two hits", " ")), Err("invalid decision columns"));
    assert_eq!(history(&FIRST.replace("\t2\t", "\t02\t")), Err("noncanonical decision assignment"));
    assert_eq!(history(&format!("{FIRST}{NEXT}{NEXT}")), Err("duplicate decision id"));
    for bad in [NEXT.replace("oak", "ash"), NEXT.replace("scene", "other"),
      NEXT.replace("stats.hp", "other"), NEXT.replace("8\ta", "8\t-")] {
      assert_eq!(history(&format!("{FIRST}{bad}")), Err("invalid decision supersession"));
    }
    let fork = NEXT.replace("\nb\t", "\nc\t");
    assert_eq!(history(&format!("{FIRST}{NEXT}{fork}")), Err("invalid decision supersession"));
  }

  #[test]
  fn exact_source_scope_and_typed_choices() {
    assert_eq!(check("", &project("invalid")), Ok(()));
    assert_eq!(check(FIRST, &BTreeMap::new()), Err("missing decision module"));
    assert_eq!(check(FIRST, &project("invalid")), Err("invalid decision source"));
    assert_eq!(check(FIRST, &project("[instance oak]\nstats.hp=2")), Err("missing decision field"));
    let text = format!("{FIRST}\nb\tscene\tgame\ton\ttrue\tEnable\tActive\tReview 8\t-\nc\tother\tgame\ton\t\"#青\"\tLabel\tShown\tReview 9\t-");
    let mut files = project("[game]\non=true\n[variant oak]\nstats.hp=2");
    files.insert("other".into(), "[game]\non=\"#青\" # label".into());
    assert_eq!(check(&text, &files), Ok(()));
    files.insert("other".into(), "[game]\non=true".into());
    assert_eq!(check(&text, &files), Err("decision conflict"));
  }

  #[test]
  fn bounded_history_and_recovery() {
    let mut text = String::from("decisions 1");
    for i in 0..16_384 {
      text.push_str(&format!("\n{i}\tm\tgame\tx{i}\t1\tr\te\tp\t-"));
    }
    assert_eq!(parse(&text).unwrap().active.len(), 16_384);
    text.push_str("\nmore");
    assert_eq!(parse(&text).err(), Some("decision record limit"));
    assert_eq!(parse(&"x".repeat((1 << 20) + 1)).err(), Some("decision byte limit"));
    assert_eq!(check(FIRST, &project("[variant oak]\nstats.hp=2")), Ok(()));
  }
}
