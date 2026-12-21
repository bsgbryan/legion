// SPDX-License-Identifier: MIT OR Apache-2.0

//! Bounded, line-oriented Composition source, not a field schema or evaluator.
//! Headers are `[game]`, `[variant alias]` or `[instance alias]`. Aliases and
//! dotted key segments match `[A-Za-z_][A-Za-z0-9_-]*`. Names are case-sensitive.
//! Spaces and tabs separate tokens; `#` starts a comment outside double quotes.
//! Values are decimal i64 (optional minus), `true`, `false`, or UTF-8 strings
//! with only `\"` and `\\` escapes. Lines end in LF, CRLF or EOF.
//! At most 1 MiB and 16,384 headers plus assignments per document. Diagnostics
//! use `path:line:column` with one-based lines and UTF-8 byte columns.

use std::{collections::BTreeMap, ops::Range};
use crate::{Value, error};
pub use crate::Diagnostic;

const MAX_BYTES: usize = 1 << 20;
const MAX_RECORDS: usize = 16_384;
const SPACE: [char; 2] = [' ', '\t'];

/// An owned source snapshot. All offsets refer to the original, unmodified text.
#[derive(Debug)]
pub struct Document {
  path: String,
  text: String,
  sections: BTreeMap<String, Section>,
}

#[derive(Debug)]
struct Section {
  header: Position,
  fields: BTreeMap<String, Field>,
}

#[derive(Debug)]
struct Field {
  position: Position,
  span: Range<usize>,
  value: Scalar,
}

#[derive(Debug)]
enum Scalar {
  Number(i64),
  Flag(bool),
  Choice(String),
}

impl Scalar {
  fn value(&self) -> Value<'_> {
    match self {
      Self::Number(n) => Value::Number(*n),
      Self::Flag(b) => Value::Flag(*b),
      Self::Choice(s) => Value::Choice(s),
    }
  }
}

#[derive(Clone, Copy, Debug)]
struct Position {
  line: usize,
  column: usize,
}

impl Position {
  const START: Self = Self { line: 1, column: 1 };

  fn fail(self, path: &str, reason: &'static str, subject: &str) -> Diagnostic {
    error(&format!("{path}:{}:{}", self.line, self.column), reason, subject)
  }
}

fn identifier(s: &str) -> bool {
  let mut bytes = s.bytes();
  bytes.next().is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
    && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

fn header(line: &str) -> Option<String> {
  let code = line.split('#').next()?.trim_end_matches(SPACE);
  let name = code.strip_prefix('[')?.strip_suffix(']')?.trim_matches(SPACE);
  if name == "game" { return Some(name.into()); }
  let (kind, rest) = name.split_once(SPACE)?;
  let alias = rest.trim_start_matches(SPACE);
  (matches!(kind, "variant" | "instance") && identifier(alias))
    .then(|| format!("{kind} {alias}"))
}

fn scalar(input: &str) -> Result<(Scalar, usize), &'static str> {
  if input.starts_with('"') {
    let mut chars = input.char_indices().skip(1);
    let mut decoded = String::new();
    while let Some((i, c)) = chars.next() {
      match c {
        '"' => {
          let tail = input[i + 1..].trim_start_matches(SPACE);
          if !tail.is_empty() && !tail.starts_with('#') { return Err("trailing string input"); }
          return Ok((Scalar::Choice(decoded), i + 1));
        }
        '\\' => match chars.next() {
          Some((_, escaped @ ('"' | '\\'))) => decoded.push(escaped),
          _ => return Err("invalid string escape"),
        },
        c if c.is_control() => return Err("control in string"),
        _ => decoded.push(c),
      }
    }
    return Err("unterminated string");
  }
  let token = input.split_once('#').map_or(input, |(s, _)| s).trim_end_matches(SPACE);
  let value = match token {
    "true" => Scalar::Flag(true),
    "false" => Scalar::Flag(false),
    "" => return Err("missing value"),
    _ => {
      let digits = token.strip_prefix('-').unwrap_or(token);
      if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err("invalid value");
      }
      Scalar::Number(token.parse().map_err(|_| "integer out of range")?)
    }
  };
  Ok((value, token.len()))
}

fn encode(value: Value<'_>) -> String {
  match value {
    Value::Number(n) => n.to_string(),
    Value::Flag(b) => b.to_string(),
    Value::Choice(s) => {
      let mut out = String::from("\"");
      for c in s.chars() {
        if matches!(c, '"' | '\\') { out.push('\\'); }
        out.push(c);
      }
      out.push('"');
      out
    }
  }
}

impl Document {
  /// Parse the first syntax error or return a snapshot. The path is a label,
  /// never opened. A fragment need not contain a game or any particular key.
  pub fn parse(path: &str, text: &str) -> Result<Self, Diagnostic> {
    if text.len() > MAX_BYTES {
      return Err(Position::START.fail(path, "source byte limit", "document"));
    }
    let mut sections = BTreeMap::new();
    let mut current: Option<&mut Section> = None;
    let mut offset = 0;
    let mut records = 0;
    for (index, raw) in text.split_inclusive('\n').enumerate() {
      let base = offset;
      offset += raw.len();
      let line = raw.strip_suffix("\r\n").or_else(|| raw.strip_suffix('\n')).unwrap_or(raw);
      let at = |byte| Position { line: index + 1, column: byte + 1 };
      if let Some(i) = line.find(|c: char| c.is_control() && c != '\t') {
        return Err(at(i).fail(path, "invalid control character", "line"));
      }
      let code = line.trim_start_matches(SPACE);
      if code.is_empty() || code.starts_with('#') { continue; }
      let start = at(line.len() - code.len());
      records += 1;
      if records > MAX_RECORDS { return Err(start.fail(path, "source record limit", "document")); }
      if code.starts_with('[') {
        let name = header(code).ok_or_else(|| start.fail(path, "invalid section", code))?;
        if sections.contains_key(&name) {
          return Err(start.fail(path, "duplicate section", &name));
        }
        current = Some(sections.entry(name).or_insert_with(|| Section {
          header: start, fields: BTreeMap::new(),
        }));
        continue;
      }
      let section = current.as_deref_mut()
        .ok_or_else(|| start.fail(path, "assignment outside section", code))?;
      let (left, right) = code.split_once('=')
        .ok_or_else(|| start.fail(path, "expected assignment", code))?;
      let key = left.trim_end_matches(SPACE);
      if !key.split('.').all(identifier) { return Err(start.fail(path, "invalid key", key)); }
      if section.fields.contains_key(key) { return Err(start.fail(path, "duplicate key", key)); }
      let input = right.trim_start_matches(SPACE);
      let byte = line.len() - input.len();
      let position = at(byte);
      let (value, len) = scalar(input).map_err(|reason| position.fail(path, reason, key))?;
      let begin = base + byte;
      section.fields.insert(key.into(), Field { position, span: begin..begin + len, value });
    }
    Ok(Self { path: path.into(), text: text.into(), sections })
  }

  /// Look up an exact full section name and key, borrowing any decoded string.
  pub fn get(&self, section: &str, key: &str) -> Option<Value<'_>> {
    Some(self.sections.get(section)?.fields.get(key)?.value.value())
  }

  /// Full names in lexical order, e.g. `instance first`.
  pub fn sections(&self) -> impl Iterator<Item = &str> {
    self.sections.keys().map(String::as_str)
  }

  /// Lexically ordered dotted keys; empty for an unknown section.
  pub fn keys(&self, section: &str) -> impl Iterator<Item = &str> {
    self.sections.get(section).into_iter().flat_map(|s| s.fields.keys().map(String::as_str))
  }

  /// Source label, one-based line and byte column of an existing value token.
  pub fn location(&self, section: &str, key: &str) -> Option<(&str, usize, usize)> {
    let pos = self.sections.get(section)?.fields.get(key)?.position;
    Some((&self.path, pos.line, pos.column))
  }

  /// Return a new source string changing only the existing value token.
  /// Missing targets, control characters and oversize edits are errors.
  pub fn replace(&self, section: &str, key: &str, value: Value<'_>) -> Result<String, Diagnostic> {
    let group = self.sections.get(section)
      .ok_or_else(|| Position::START.fail(&self.path, "unknown section", section))?;
    let field = group.fields.get(key)
      .ok_or_else(|| group.header.fail(&self.path, "unknown key", key))?;
    let fail = |reason| field.position.fail(&self.path, reason, key);
    let available = MAX_BYTES - (self.text.len() - field.span.len());
    if let Value::Choice(s) = value {
      if s.len() > available { return Err(fail("source byte limit")); }
      if s.chars().any(char::is_control) { return Err(fail("control in string")); }
    }
    let token = encode(value);
    if token.len() > available { return Err(fail("source byte limit")); }
    let mut out = self.text.clone();
    out.replace_range(field.span.clone(), &token);
    Ok(out)
  }

  /// Compact, comment-free source in lexical section and key order. LF between
  /// records, no terminal newline, so canonicalization cannot exceed the input budget.
  pub fn canonical(&self) -> String {
    let mut out = String::new();
    for (name, section) in &self.sections {
      if !out.is_empty() { out.push('\n'); }
      out.push('[');
      out.push_str(name);
      out.push(']');
      for (key, field) in &section.fields {
        out.push('\n');
        out.push_str(key);
        out.push('=');
        out.push_str(&encode(field.value.value()));
      }
    }
    out
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn parse(text: &str) -> Document { Document::parse("scene", text).unwrap() }

  #[test]
  fn edit_preserves_every_other_byte() {
    let before = "# π\r\n [instance first] # note\r\n\trole.player =  ";
    let after = " \t# keep = 3\r\nvalue.amount=-02";
    let doc = parse(&format!("{before}\"猫#=\\\"\\\\\"{after}"));
    let name = "instance first";
    assert_eq!(doc.location(name, "role.player"), Some(("scene", 3, 17)));
    assert_eq!(doc.get(name, "role.player"), Some(Value::Choice("猫#=\"\\")));
    let edited = doc.replace(name, "role.player", Value::Choice("#\"\\" )).unwrap();
    assert_eq!(edited, format!("{before}\"#\\\"\\\\\"{after}"));
    assert_eq!(parse(&edited).get(name, "role.player"), Some(Value::Choice("#\"\\")));
    assert_eq!(doc.get(name, "value.amount"), Some(Value::Number(-2)));
    assert_eq!(doc.replace(name, "value.amount", Value::Flag(false)).unwrap(),
      format!("{before}\"猫#=\\\"\\\\\" \t# keep = 3\r\nvalue.amount=false"));
  }

  #[test]
  fn canonical_is_ordered_and_idempotent() {
    let doc = parse("[variant z]\na=true#x\n[instance  b]\n[game]\nz=-0\na=\"\"\n[instance a]\n");
    let expected = "[game]\na=\"\"\nz=0\n[instance a]\n[instance b]\n[variant z]\na=true";
    assert_eq!(doc.sections().collect::<Vec<_>>(), ["game", "instance a", "instance b", "variant z"]);
    assert_eq!(doc.keys("game").collect::<Vec<_>>(), ["a", "z"]);
    assert_eq!(doc.keys("absent").count(), 0);
    assert_eq!(doc.get("game", "missing"), None);
    assert_eq!(doc.canonical(), expected);
    assert_eq!(parse(expected).canonical(), expected);
    assert_eq!(parse("\t# blank\r\n").canonical(), "");
  }

  #[test]
  fn rejects_malformed_records_without_shadowing() {
    for (line, reason) in [
      ("[game]", "duplicate section"), ("[game x]", "invalid section"),
      ("[variant]", "invalid section"), ("[instance a b]", "invalid section"),
      ("[instance a]junk", "invalid section"), ("[variant x", "invalid section"),
      ("[other]", "invalid section"), ("[variant 1]", "invalid section"),
      ("x=2", "duplicate key"), ("x", "expected assignment"),
      ("=0", "invalid key"), (".a=0", "invalid key"), ("a.=0", "invalid key"),
      ("a..b=0", "invalid key"), ("a b=0", "invalid key"), ("é=0", "invalid key"),
      ("y=#empty", "missing value"), ("y=TRUE", "invalid value"),
      ("y=1.0", "invalid value"), ("y=+1", "invalid value"), ("y=-", "invalid value"),
      ("y=true false", "invalid value"), ("y=\"a\"x", "trailing string input"),
      ("y=\"#", "unterminated string"), ("y=\"a\\", "invalid string escape"),
      ("y=\"\\n\"", "invalid string escape"), ("y=\"\t\"", "control in string"),
      ("#\0", "invalid control character"), ("y=1\r", "invalid control character"),
      ("y=9223372036854775808", "integer out of range"),
      ("y=-9223372036854775809", "integer out of range"),
    ] {
      let err = Document::parse("scene", &format!("[game]\nx=1\n{line}")).unwrap_err();
      assert_eq!(err.reason, reason, "{line:?}");
      assert!(err.path.starts_with("scene:3:"));
    }
    assert_eq!(Document::parse("p", "x=0").unwrap_err().reason, "assignment outside section");
    assert_eq!(Document::parse("p", "[game]\r\n  x =  ?\nx=1").unwrap_err(),
      error("p:2:8", "invalid value", "x"));
  }

  #[test]
  fn edits_fail_at_the_closest_existing_location() {
    let doc = parse("\n [game]\nx=1");
    for (section, key, value, path, reason) in [
      ("bad", "x", "", "scene:1:1", "unknown section"),
      ("game", "bad", "", "scene:2:2", "unknown key"),
      ("game", "x", "a\nb", "scene:3:3", "control in string"),
    ] {
      let err = doc.replace(section, key, Value::Choice(value)).unwrap_err();
      assert_eq!((err.path.as_str(), err.reason), (path, reason));
    }
    for n in [i64::MIN, i64::MAX] {
      let edited = doc.replace("game", "x", Value::Number(n)).unwrap();
      assert_eq!(parse(&edited).get("game", "x"), Some(Value::Number(n)));
    }
  }

  #[test]
  fn byte_and_record_budgets_are_inclusive() {
    let mut full = String::from("[game]\nx=0#");
    full.push_str(&"a".repeat(MAX_BYTES - full.len()));
    let doc = parse(&full);
    assert_eq!(doc.replace("game", "x", Value::Number(0)).unwrap(), full);
    assert_eq!(doc.replace("game", "x", Value::Choice("" )).unwrap_err().reason, "source byte limit");
    full.push('a');
    assert_eq!(Document::parse("p", &full).unwrap_err().reason, "source byte limit");

    let mut many = String::from("[game]");
    for i in 1..MAX_RECORDS { many.push_str(&format!("\nx{i}={i}")); }
    let doc = parse(&many);
    assert_eq!(doc.keys("game").count(), MAX_RECORDS - 1);
    assert_eq!(parse(&doc.canonical()).canonical(), doc.canonical());
    many.push_str("\n[variant one]");
    assert_eq!(Document::parse("p", &many).unwrap_err().reason, "source record limit");
    assert_eq!(parse("[game]\nx=false").get("game", "x"), Some(Value::Flag(false)));
  }
}
