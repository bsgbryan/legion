// SPDX-License-Identifier: MIT OR Apache-2.0
//! Isolated source edits and exact proposal review. No filesystem or approval calls.
use crate::{
  Diagnostic, Files, Result,
  decisions::Intent,
  project::{Inspection, Profile},
};
use legion_composition::{game::Scalar, identity::Id, source::Document};
use std::collections::BTreeSet;

/// Narrow, data-only changes. No operation accepts a path to executable code.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Edit {
  /// Replace a single existing configuration or role value, retaining all other bytes.
  Set(String, String, String, Scalar),
  /// Change only an instance or variant alias; the ID remains unchanged.
  Rename(String, String, String),
  /// Append one or more complete new instance/variant declarations.
  Append(String, String),
  /// Regenerate pins explicitly for the proposed selection, never implicitly on build.
  UpdateLock,
  /// Append one accepted decision or supersession to an existing history.
  Decision(String),
}
/// Exact line hunk after removing the longest common prefix and suffix.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Hunk {
  /// Authorized file label.
  pub file: String,
  /// First affected line, one based.
  pub line: usize,
  /// Replaced bytes.
  pub removed: String,
  /// Replacement bytes.
  pub added: String,
}
fn diff(name: &str, before: &str, after: &str) -> Hunk {
  let a: Vec<_> = before.split_inclusive('\n').collect();
  let b: Vec<_> = after.split_inclusive('\n').collect();
  let first = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
  let tail = a[first..].iter().rev().zip(b[first..].iter().rev()).take_while(|(x, y)| x == y).count();
  Hunk {
    file: name.into(),
    line: first + 1,
    removed: a[first..a.len() - tail].concat(),
    added: b[first..b.len() - tail].concat(),
  }
}
/// Validated proposal bound by borrow to its immutable host and base inputs.
#[derive(Debug, Eq, PartialEq)]
pub struct Proposal {
  pub(crate) base: Files,
  pub(crate) proposed: Files,
  pub(crate) edits: Vec<Edit>,
  pub(crate) intent: Intent,
  before: Option<Inspection>,
  after: Inspection,
  consumers: BTreeSet<Id>,
}
impl Proposal {
  /// Exact initial inputs, including read-only dependencies.
  pub fn base(&self) -> &Files {
    &self.base
  }
  /// Isolated new inputs; no mutation of the accepted project.
  pub fn proposed(&self) -> &Files {
    &self.proposed
  }
  /// Initial costs if the original pins are still available.
  pub fn before(&self) -> Option<&Inspection> {
    self.before.as_ref()
  }
  /// Result of checking both targets against the candidate inputs.
  pub fn after(&self) -> &Inspection {
    &self.after
  }
  /// Design summary, not a prompt or approval token.
  pub fn intent(&self) -> &Intent {
    &self.intent
  }
  /// Directly changed occurrences and consumers of updated packages.
  pub fn consumers(&self) -> &BTreeSet<Id> {
    &self.consumers
  }
  /// Review every changed byte, including comments and newline style.
  pub fn changes(&self) -> Vec<Hunk> {
    self
      .base
      .iter()
      .filter(|(n, s)| self.proposed[*n] != **s)
      .map(|(n, s)| diff(n, s, &self.proposed[n]))
      .collect()
  }
  /// Rebuild against current inputs. Any change invalidates the old review.
  pub fn validate(&self, profile: &Profile<'_>, current: &Files) -> Result<()> {
    if current != &self.base || profile.propose(current, self.intent.clone(), self.edits.clone())? != *self {
      return Err(Diagnostic::new("conflict.stale", "project or validation changed", "proposal"));
    }
    Ok(())
  }
}
fn rename(name: &str, source: &str, section: &str, alias: &str) -> Result<String> {
  let (kind, old) = section.split_once(' ').ok_or("expected named section")?;
  if !matches!(kind, "variant" | "instance")
    || alias.is_empty()
    || !alias.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
  {
    return Err("invalid alias".into());
  }
  let mut pos = 0;
  for line in source.split_inclusive('\n') {
    let code = line.split('#').next().unwrap_or_default().trim();
    if let Some(header) = code.strip_prefix('[').and_then(|s| s.strip_suffix(']'))
      && header.split_ascii_whitespace().eq([kind, old])
    {
      let start =
        pos + line.find('[').ok_or("invalid header")? + 1 + header.rfind(old).ok_or("invalid alias")?;
      let mut next = source.to_string();
      next.replace_range(start..start + old.len(), alias);
      Document::parse(name, &next)?;
      return Ok(next);
    }
    pos += line.len();
  }
  Err("unknown section".into())
}
impl Profile<'_> {
  /// Validate a bounded batch against a private copy. Incomplete intent can be
  /// reviewed but cannot be approved. A lock edit must be explicit and last.
  pub fn propose(&self, base: &Files, intent: Intent, edits: Vec<Edit>) -> Result<Proposal> {
    if edits.is_empty() || edits.len() > 64 {
      return Err("edit limit".into());
    }
    let mut proposed = base.clone();
    let mut changed = BTreeSet::new();
    for (i, edit) in edits.iter().enumerate() {
      let name = match edit {
        Edit::UpdateLock => {
          if i + 1 != edits.len() {
            return Err("lock update must be last".into());
          }
          let update = self.update(&proposed)?;
          changed.extend(update.changed);
          changed.extend(update.consumers);
          proposed.insert("Game.lock".into(), update.lock.render());
          continue;
        }
        Edit::Decision(record) => {
          if record.contains(['\n', '\r']) {
            return Err("expected one decision".into());
          }
          let text = proposed.get_mut("Decisions.lap").ok_or("missing decision history")?;
          if text.is_empty() {
            text.push_str("decisions 1");
          }
          if !text.ends_with('\n') {
            text.push('\n');
          }
          text.push_str(record);
          text.push('\n');
          continue;
        }
        Edit::Set(n, ..) | Edit::Rename(n, ..) | Edit::Append(n, ..) => n,
      };
      if !name.ends_with(".legion") {
        return Err("not a game module".into());
      }
      let source = proposed.get_mut(name).ok_or("unknown module")?;
      let doc = Document::parse(name, source)?;
      let next = match edit {
        Edit::Set(_, section, key, value) => {
          if !key.starts_with("value.") && !key.starts_with("role.") {
            return Err("not a configurable field".into());
          }
          doc.replace(section, key, value.value())?
        }
        Edit::Rename(_, section, alias) => rename(name, source, section, alias)?,
        Edit::Append(_, block) => {
          let fragment = Document::parse(name, block)?;
          if fragment.sections().next().is_none() || fragment.sections().any(|s| s == "game") {
            return Err("expected new named sections".into());
          }
          let newline = if source.contains("\r\n") { "\r\n" } else { "\n" };
          format!("{source}{newline}{block}")
        }
        _ => return Err("invalid edit".into()),
      };
      Document::parse(name, &next)?;
      *source = next;
    }
    if &proposed == base {
      return Err("no change".into());
    }
    let before = match self.inspect(base) {
      Ok(v) => Some(v),
      Err(d) if d.code == "dependency.invalid" && edits == [Edit::UpdateLock] => None,
      Err(d) => return Err(d),
    };
    let after = self.inspect(&proposed)?;
    let consumers = after
      .game
      .occurrences
      .iter()
      .filter(|o| {
        changed.contains(&o.package) || before.as_ref().is_none_or(|b| !b.game.occurrences.contains(o))
      })
      .map(|o| o.id)
      .collect();
    Ok(Proposal { base: base.clone(), proposed, edits, intent, before, after, consumers })
  }
}
#[test]
fn local_change_preserves_lock_and_rejects_stale_source() {
  use crate::project::{fixture, with_village};
  with_village(|profile| {
    let mut files = fixture();
    let edit = Edit::Set(
      "Game.legion".into(),
      "variant red_crystal".into(),
      "value.amount".into(),
      Scalar::Number(20),
    );
    let proposal = profile.propose(&files, Intent::default(), vec![edit]).unwrap();
    assert_eq!(proposal.changes().len(), 1);
    assert_eq!(proposal.consumers().len(), 1);
    assert_eq!(proposal.changes()[0].added, proposal.changes()[0].removed.replace("10", "20"));
    assert_eq!(files["Game.lock"], proposal.proposed()["Game.lock"]);
    files.get_mut("scene.legion").unwrap().push_str("# manual edit");
    assert_eq!(proposal.validate(profile, &files).unwrap_err().code, "conflict.stale");
  });
}
