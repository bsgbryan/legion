// SPDX-License-Identifier: MIT OR Apache-2.0
//! Strict JSON for bounded CLI requests. Numbers retain their exact spelling.

use std::collections::BTreeMap;
use std::fmt::{self, Write};

/// Maximum incoming JSON document size, in UTF-8 bytes.
pub(crate) const LIMIT: usize = 64 * 1024;
const DEPTH: usize = 48;

/// JSON object with unique, decoded keys.
pub(crate) type Object = BTreeMap<String, Value>;

/// A parsed JSON value. Display emits compact JSON in deterministic key order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
  /// JSON null.
  Null,
  /// Boolean literal.
  Bool(bool),
  /// Validated JSON number token, never converted to floating point.
  Number(String),
  /// Decoded Unicode string.
  Text(String),
  /// Ordered elements.
  Array(Vec<Value>),
  /// Named members.
  Object(Object),
}

impl Value {
  /// Borrow a string without coercing other types.
  pub(crate) fn text(&self) -> Option<&str> {
    match self {
      Self::Text(s) => Some(s),
      _ => None,
    }
  }

  /// Borrow an object without coercing other types.
  pub(crate) fn object(&self) -> Option<&Object> {
    match self {
      Self::Object(map) => Some(map),
      _ => None,
    }
  }
}

/// Encode one JSON string, including delimiters. Output is at most 6n + 2 bytes.
pub(crate) fn quote(s: &str) -> String {
  let mut out = String::with_capacity(s.len() + 2);
  out.push('"');
  for c in s.chars() {
    match c {
      '"' => out.push_str("\\\""),
      '\\' => out.push_str("\\\\"),
      '\n' => out.push_str("\\n"),
      '\r' => out.push_str("\\r"),
      '\t' => out.push_str("\\t"),
      '\x08' => out.push_str("\\b"),
      '\x0c' => out.push_str("\\f"),
      '\0'..='\x1f' => write!(out, "\\u{:04x}", c as u32).expect("writing to String"),
      _ => out.push(c),
    }
  }
  out.push('"');
  out
}

impl fmt::Display for Value {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Null => f.write_str("null"),
      Self::Bool(b) => b.fmt(f),
      Self::Number(n) => f.write_str(n),
      Self::Text(s) => f.write_str(&quote(s)),
      Self::Array(items) => {
        f.write_str("[")?;
        for (i, item) in items.iter().enumerate() {
          if i != 0 {
            f.write_str(",")?;
          }
          item.fmt(f)?;
        }
        f.write_str("]")
      }
      Self::Object(map) => {
        f.write_str("{")?;
        for (i, (key, value)) in map.iter().enumerate() {
          if i != 0 {
            f.write_str(",")?;
          }
          write!(f, "{}:{value}", quote(key))?;
        }
        f.write_str("}")
      }
    }
  }
}

/// Parse exactly one document, allowing at most 48 nested containers.
pub(crate) fn parse(input: &str) -> Option<Value> {
  if input.len() > LIMIT {
    return None;
  }
  let mut parser = Parser(input);
  let value = parser.value(DEPTH)?;
  parser.space();
  parser.0.is_empty().then_some(value)
}

struct Parser<'a>(&'a str);

impl Parser<'_> {
  fn space(&mut self) {
    self.0 = self.0.trim_start_matches([' ', '\t', '\r', '\n']);
  }

  fn take(&mut self, prefix: &str) -> bool {
    if let Some(rest) = self.0.strip_prefix(prefix) {
      self.0 = rest;
      true
    } else {
      false
    }
  }

  fn next(&mut self) -> Option<char> {
    let c = self.0.chars().next()?;
    self.0 = &self.0[c.len_utf8()..];
    Some(c)
  }

  fn hex(&mut self) -> Option<u32> {
    let mut n = 0;
    for _ in 0..4 {
      n = n * 16 + self.next()?.to_digit(16)?;
    }
    Some(n)
  }

  fn unicode(&mut self) -> Option<char> {
    let high = self.hex()?;
    if !(0xd800..=0xdbff).contains(&high) {
      return char::from_u32(high);
    }
    if !self.take("\\u") {
      return None;
    }
    let low = self.hex()?;
    if !(0xdc00..=0xdfff).contains(&low) {
      return None;
    }
    char::from_u32(0x10000 + ((high - 0xd800) << 10) + low - 0xdc00)
  }

  fn string(&mut self) -> Option<String> {
    if !self.take("\"") {
      return None;
    }
    let mut out = String::new();
    loop {
      out.push(match self.next()? {
        '"' => return Some(out),
        '\0'..='\x1f' => return None,
        '\\' => match self.next()? {
          c @ ('"' | '/' | '\\') => c,
          'b' => '\x08',
          'f' => '\x0c',
          'n' => '\n',
          'r' => '\r',
          't' => '\t',
          'u' => self.unicode()?,
          _ => return None,
        },
        c => c,
      });
    }
  }

  fn digits(&mut self) -> Option<()> {
    let before = self.0.len();
    self.0 = self.0.trim_start_matches(|c: char| c.is_ascii_digit());
    (self.0.len() < before).then_some(())
  }

  fn number(&mut self) -> Option<Value> {
    let start = self.0;
    self.take("-");
    if !self.take("0") {
      self.digits()?;
    }
    if self.take(".") {
      self.digits()?;
    }
    if self.take("e") || self.take("E") {
      if !self.take("+") {
        self.take("-");
      }
      self.digits()?;
    }
    Some(Value::Number(start[..start.len() - self.0.len()].into()))
  }

  fn value(&mut self, depth: usize) -> Option<Value> {
    self.space();
    if self.take("null") {
      return Some(Value::Null);
    }
    if self.take("true") {
      return Some(Value::Bool(true));
    }
    if self.take("false") {
      return Some(Value::Bool(false));
    }
    if self.0.starts_with('"') {
      return self.string().map(Value::Text);
    }
    if self.take("[") {
      let remaining = depth.checked_sub(1)?;
      let mut items = Vec::new();
      self.space();
      if !self.take("]") {
        loop {
          items.push(self.value(remaining)?);
          self.space();
          if self.take("]") {
            break;
          }
          if !self.take(",") {
            return None;
          }
        }
      }
      return Some(Value::Array(items));
    }
    if self.take("{") {
      let remaining = depth.checked_sub(1)?;
      let mut map = Object::new();
      self.space();
      if !self.take("}") {
        loop {
          self.space();
          let key = self.string()?;
          self.space();
          if !self.take(":") || map.insert(key, self.value(remaining)?).is_some() {
            return None;
          }
          self.space();
          if self.take("}") {
            break;
          }
          if !self.take(",") {
            return None;
          }
        }
      }
      return Some(Value::Object(map));
    }
    self.number()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn unicode_and_escaping() {
    let s: String = ('\0'..='\x1f').chain("\"\\/🌍é".chars()).collect();
    assert_eq!(parse(&quote(&s)), Some(Value::Text(s)));
    assert_eq!(
      parse(r#""\uD83C\udf0d\/\u00e9""#).unwrap().to_string(),
      "\"🌍/é\""
    );
    for bad in [
      r#""\ud800""#,
      r#""\udfff""#,
      r#""\ud800\u0000""#,
      r#""\u0界00""#,
      r#""\x00""#,
      "\"a\nb\"",
      r#"{"a":1,"\u0061":2}"#,
    ] {
      assert_eq!(parse(bad), None, "{bad}");
    }
  }

  #[test]
  fn strict_grammar_and_canonical_keys() {
    let v = parse(" \t{\"z\": [true,false,null, -0.2E+9999], \"a\":0}\r\n").unwrap();
    assert_eq!(v.to_string(), r#"{"a":0,"z":[true,false,null,-0.2E+9999]}"#);
    assert_eq!(parse(&v.to_string()), Some(v));
    for bad in [
      "",
      "00",
      "-01",
      "+1",
      "1.",
      ".1",
      "-",
      "1e",
      "2E-",
      "1e+-2",
      "NaN",
      "∞",
      "1 2",
      "true\u{a0}",
      "[1,]",
      "[1 2]",
      "{\"x\":1,}",
      "{x:2}",
      "null!",
    ] {
      assert_eq!(parse(bad), None, "{bad}");
    }
  }

  #[test]
  fn exact_budgets() {
    let nested = format!("{}0{}", "[".repeat(DEPTH), "]".repeat(DEPTH));
    assert_eq!(parse(&nested).unwrap().to_string(), nested);
    assert!(parse(&format!("[{nested}]")).is_none());
    let wide = format!("[{}0] ", "0,".repeat((LIMIT - 4) / 2));
    assert_eq!(wide.len(), LIMIT);
    assert_eq!(parse(&wide).unwrap().to_string(), wide.trim_end());
    assert!(parse(&format!("{wide} ")).is_none());
  }
}
