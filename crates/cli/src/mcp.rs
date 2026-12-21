// SPDX-License-Identifier: MIT OR Apache-2.0
//! Serial, tools-only MCP transport. Legacy initialization is process-local;
//! modern requests carry their own version and capabilities.

use crate::json::{self, Object, Value, quote};
use std::collections::BTreeMap;
use std::io::{self, BufRead, Read, Write};

const RESPONSE: usize = 256 * 1024;
const LEGACY: &str = "2025-11-25";
const MODERN: &str = "2026-07-28";
const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const CAPS: &str = "io.modelcontextprotocol/clientCapabilities";
const CLIENT: &str = "io.modelcontextprotocol/clientInfo";

type Args = BTreeMap<String, String>;
type Dispatch<'a> = dyn FnMut(&str, Args) -> Result<String, String> + 'a;
type Reply = Result<String, Fault>;

#[derive(Default, PartialEq)]
enum Phase {
  #[default]
  New,
  Waiting,
  Ready,
}

struct Fault(i32, &'static str);
const INVALID: Fault = Fault(-32600, "Invalid Request");
const PARAMS: Fault = Fault(-32602, "Invalid params");
const UNKNOWN: Fault = Fault(-32601, "Method not found");
const LARGE: Fault = Fault(-32603, "Response exceeds 256 KiB");

fn error(id: &str, Fault(code, message): Fault) -> String {
  format!(
    r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":{code},"message":{}}}}}"#,
    quote(message)
  )
}

fn info() -> String {
  let version = option_env!("CARGO_PKG_VERSION").unwrap_or("development");
  format!(r#"{{"name":"legion","version":{}}}"#, quote(version))
}

fn wire_name(name: &str) -> String {
  format!("legion_{}", name.replace('.', "_"))
}

fn list() -> Reply {
  let mut tools = String::from("\"tools\":[");
  for &(name, description, args) in crate::TOOLS {
    let properties = args
      .iter()
      .map(|key| format!(r#"{}:{{"type":"string"}}"#, quote(key)))
      .collect::<Vec<_>>()
      .join(",");
    if !tools.ends_with('[') {
      tools.push(',');
    }
    tools.push_str(&format!(
      r#"{{"name":{},"description":{},"inputSchema":{{"type":"object","properties":{{{properties}}}}}}}"#,
      quote(&wire_name(name)), quote(description)
    ));
    if tools.len() > RESPONSE {
      return Err(LARGE);
    }
  }
  tools.push(']');
  Ok(tools)
}

fn content(text: &str, failed: bool) -> Reply {
  if text.len() > RESPONSE {
    return Err(LARGE);
  }
  Ok(format!(
    r#""content":[{{"type":"text","text":{}}}],"isError":{failed}"#,
    quote(text)
  ))
}

fn call(params: &Object, dispatch: &mut Dispatch<'_>) -> Reply {
  let name = params.get("name").and_then(Value::text).ok_or(PARAMS)?;
  // Never invert the lossy wire-name mapping or fall back to a raw LAP method.
  let mut matches = crate::TOOLS.iter().filter(|tool| wire_name(tool.0) == name);
  let &(lap, _, allowed) = matches.next().ok_or(Fault(-32602, "Unknown tool"))?;
  if matches.next().is_some() {
    return Err(Fault(-32603, "Ambiguous tool name"));
  }
  let mut args = Args::new();
  if let Some(value) = params.get("arguments") {
    for (key, value) in value.object().ok_or(PARAMS)? {
      if !allowed.contains(&key.as_str()) {
        return content("Unexpected argument; use only the listed properties", true);
      }
      let Some(s) = value.text() else {
        return content("Expected string argument", true);
      };
      args.insert(key.clone(), s.into());
    }
  }
  match dispatch(lap, args) {
    Ok(text) => content(&text, false),
    Err(text) => content(&text, true),
  }
}

fn client_info(value: &Value) -> bool {
  value.object().is_some_and(|obj| {
    ["name", "version"]
      .iter()
      .all(|key| obj.get(*key).and_then(Value::text).is_some())
  })
}

fn route(
  method: &str,
  params: &Object,
  modern: bool,
  phase: &mut Phase,
  dispatch: &mut Dispatch<'_>,
) -> Reply {
  match method {
    "ping" => Ok(String::new()),
    "server/discover" if modern => Ok(format!(
      r#""supportedVersions":["{MODERN}","{LEGACY}"],"capabilities":{{"tools":{{}}}}"#
    )),
    "server/discover" if *phase == Phase::New => Err(PARAMS),
    "initialize" if !modern => {
      if *phase != Phase::New {
        return Err(INVALID);
      }
      if params
        .get("protocolVersion")
        .and_then(Value::text)
        .is_none()
        || params.get("capabilities").and_then(Value::object).is_none()
        || !params.get("clientInfo").is_some_and(client_info)
      {
        return Err(PARAMS);
      }
      // For an unsupported handshake version, offer our supported legacy revision.
      *phase = Phase::Waiting;
      Ok(format!(
        r#""protocolVersion":"{LEGACY}","capabilities":{{"tools":{{}}}},"serverInfo":{}"#,
        info()
      ))
    }
    "tools/list" | "tools/call" if !modern && *phase != Phase::Ready => {
      Err(Fault(-32002, "Server not initialized"))
    }
    "tools/list" if params.contains_key("cursor") => Err(Fault(-32602, "Invalid cursor")),
    "tools/list" => list(),
    "tools/call" if params.contains_key("task") => Err(PARAMS),
    "tools/call" => call(params, dispatch),
    _ => Err(UNKNOWN),
  }
}

fn optional_object<'a>(value: Option<&'a Value>, empty: &'a Object) -> Option<&'a Object> {
  value.map_or(Some(empty), Value::object)
}

fn request(msg: &Object, phase: &mut Phase, dispatch: &mut Dispatch<'_>) -> Option<String> {
  let invalid = || Some(error("null", INVALID));
  if msg.get("jsonrpc").and_then(Value::text) != Some("2.0") {
    return invalid();
  }
  if msg.contains_key("result") || msg.contains_key("error") {
    // We never send requests. Don't start a reply loop with an unsolicited response.
    if !msg.contains_key("method") && msg.contains_key("id") {
      return None;
    }
    return invalid();
  }
  let Some(method) = msg.get("method").and_then(Value::text) else {
    return invalid();
  };
  let id = match msg.get("id") {
    Some(v @ Value::Text(_)) => v.to_string(),
    Some(Value::Number(n)) if !n.contains(['.', 'e', 'E']) => n.clone(),
    Some(_) => return invalid(),
    None => {
      // Serial dispatch has no in-flight request when we read a cancellation.
      // Unknown, late and cancelled notifications must never invoke a tool.
      if method == "notifications/initialized"
        && *phase == Phase::Waiting
        && msg.get("params").is_none_or(|p| {
          p.object()
            .is_some_and(|obj| obj.get("_meta").is_none_or(|m| m.object().is_some()))
        })
      {
        *phase = Phase::Ready;
      }
      return None;
    }
  };
  let empty = Object::new();
  let Some(params) = optional_object(msg.get("params"), &empty) else {
    return Some(error(&id, PARAMS));
  };
  let Some(meta) = optional_object(params.get("_meta"), &empty) else {
    return Some(error(&id, PARAMS));
  };
  let modern = meta.contains_key(VERSION) || meta.contains_key(CAPS) || meta.contains_key(CLIENT);
  if modern {
    let Some(version) = meta.get(VERSION).and_then(Value::text) else {
      return Some(error(&id, PARAMS));
    };
    if version != MODERN {
      return Some(format!(
        r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":-32022,"message":"Unsupported protocol version","data":{{"supported":["{MODERN}","{LEGACY}"],"requested":{}}}}}}}"#,
        quote(version)
      ));
    }
    if meta.get(CAPS).and_then(Value::object).is_none()
      || meta.get(CLIENT).is_some_and(|v| !client_info(v))
    {
      return Some(error(&id, PARAMS));
    }
  }
  let mut fields = match route(method, params, modern, phase, dispatch) {
    Ok(fields) => fields,
    Err(fault) => return Some(error(&id, fault)),
  };
  if modern {
    if !fields.is_empty() {
      fields.push(',');
    }
    fields.push_str(&format!(
      r#""resultType":"complete","_meta":{{"io.modelcontextprotocol/serverInfo":{}}}"#,
      info()
    ));
  }
  let response = format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{{fields}}}}}"#);
  Some(if response.len() > RESPONSE {
    error(&id, LARGE)
  } else {
    response
  })
}

fn run(
  mut input: impl BufRead,
  mut output: impl Write,
  dispatch: &mut Dispatch<'_>,
) -> io::Result<()> {
  let mut phase = Phase::default();
  let mut line = Vec::new();
  loop {
    line.clear();
    // Permit a full payload plus CRLF. Drain excess without allocating its tail.
    if input
      .by_ref()
      .take((json::LIMIT + 2) as u64)
      .read_until(b'\n', &mut line)?
      == 0
    {
      return Ok(());
    }
    if line.last() == Some(&b'\n') {
      line.pop();
      if line.last() == Some(&b'\r') {
        line.pop();
      }
    } else if line.len() > json::LIMIT {
      input.skip_until(b'\n')?;
    }
    let response = match std::str::from_utf8(&line).ok().and_then(json::parse) {
      Some(Value::Object(msg)) => request(&msg, &mut phase, dispatch),
      Some(_) => Some(error("null", INVALID)),
      None => Some(error("null", Fault(-32700, "Parse error"))),
    };
    if let Some(response) = response {
      output.write_all(response.as_bytes())?;
      output.write_all(b"\n")?;
      output.flush()?;
    }
  }
}

/// Serve newline-framed MCP until EOF. Dispatch returns serialized LAP JSON on
/// both paths and must not write to stdout. Only transport I/O errors escape.
pub(crate) fn serve(
  mut dispatch: impl FnMut(&str, BTreeMap<String, String>) -> Result<String, String>,
) -> io::Result<()> {
  run(io::stdin().lock(), io::stdout().lock(), &mut dispatch)
}

#[cfg(test)]
mod tests {
  use super::*;

  const INIT: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#;
  const READY: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
  const LIST: &str = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;
  const PING: &str = r#"{"jsonrpc":"2.0","id":"a\n🌍","method":"ping"}"#;

  fn exchange(input: &[u8], dispatch: &mut Dispatch<'_>) -> Vec<String> {
    let mut out = Vec::new();
    run(io::BufReader::with_capacity(37, input), &mut out, dispatch).unwrap();
    String::from_utf8(out)
      .unwrap()
      .lines()
      .map(String::from)
      .collect()
  }

  fn no_call(_: &str, _: Args) -> Result<String, String> {
    panic!("unexpected dispatch")
  }

  fn field(line: &str, key: &str) -> Value {
    let Value::Object(mut obj) = json::parse(line).unwrap() else {
      panic!("not an object")
    };
    obj.remove(key).unwrap()
  }

  fn code(line: &str) -> String {
    field(line, "error").object().unwrap()["code"].to_string()
  }

  #[test]
  fn lifecycle_and_surface() {
    let input = [READY, LIST, INIT, LIST, PING, READY, LIST, INIT].join("\n");
    let out = exchange(input.as_bytes(), &mut no_call);
    assert_eq!(out.len(), 6);
    assert_eq!(code(&out[0]), "-32002");
    assert_eq!(
      field(&out[1], "result").object().unwrap()["protocolVersion"].text(),
      Some(LEGACY)
    );
    assert_eq!(code(&out[2]), "-32002");
    assert_eq!(field(&out[3], "id").text(), Some("a\n🌍"));
    assert_eq!(field(&out[3], "result"), Value::Object(Object::new()));
    assert!(!out[4].contains("additionalProperties"));
    let result = field(&out[4], "result");
    let Value::Array(tools) = &result.object().unwrap()["tools"] else {
      panic!()
    };
    assert_eq!(tools.len(), crate::TOOLS.len());
    let mut names = std::collections::BTreeSet::new();
    for (tool, &(lap, desc, args)) in tools.iter().zip(crate::TOOLS) {
      let obj = tool.object().unwrap();
      let name = obj["name"].text().unwrap();
      assert_eq!(name, format!("legion_{}", lap.replace('.', "_")));
      assert!(names.insert(name));
      assert_eq!(obj["description"].text(), Some(desc));
      let schema = obj["inputSchema"].object().unwrap();
      let props = schema["properties"].object().unwrap();
      assert_eq!(props.len(), args.len());
      for &key in args {
        assert_eq!(props[key].object().unwrap()["type"].text(), Some("string"));
      }
    }
    assert_eq!(code(&out[5]), "-32600");
  }

  #[test]
  fn modern_discovery_does_not_initialize_legacy() {
    let discover = r#"{"jsonrpc":"2.0","id":3,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}"#;
    let input = [
      discover,
      &discover.replace("server/discover", "tools/list"),
      LIST,
      &discover.replace(MODERN, "future"),
      &discover.replace(CAPS, "missing"),
    ]
    .join("\n");
    let out = exchange(input.as_bytes(), &mut no_call);
    assert_eq!(out.len(), 5);
    assert!(out[0].contains(r#""supportedVersions":["2026-07-28","2025-11-25"]"#));
    assert!(out[1].contains(r#""resultType":"complete""#));
    assert!(out[1].contains("io.modelcontextprotocol/serverInfo"));
    assert_eq!(code(&out[2]), "-32002");
    assert_eq!(code(&out[3]), "-32022");
    assert_eq!(code(&out[4]), "-32602");
  }

  #[test]
  fn rpc_errors_and_silent_notifications() {
    let input = [
      "{",
      "[]",
      "null",
      r#"{"id":0,"method":"ping"}"#,
      r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#,
      r#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#,
      r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
      r#"{"jsonrpc":"2.0","id":2,"method":"ping","params":[]}"#,
      r#"{"jsonrpc":"2.0","id":3,"method":"arbitrary"}"#,
      r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":4}}"#,
      r#"{"jsonrpc":"2.0","method":"unknown"}"#,
      r#"{"jsonrpc":"2.0","id":4,"result":{}}"#,
    ]
    .join("\n");
    let out = exchange(input.as_bytes(), &mut no_call);
    assert_eq!(
      out.iter().map(|s| code(s)).collect::<Vec<_>>(),
      [
        "-32700", "-32600", "-32600", "-32600", "-32600", "-32600", "-32602", "-32602", "-32601"
      ]
    );
  }

  #[test]
  fn allowlist_and_serialized_results() {
    let &(lap, _, keys) = crate::TOOLS.iter().find(|t| !t.2.is_empty()).unwrap();
    let name = wire_name(lap);
    let invoke = |tool: &str, key: &str, value: &str| {
      format!(
        r#"{{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{{"name":{},"arguments":{{{}:{value}}}}}}}"#,
        quote(tool),
        quote(key)
      )
    };
    let good = invoke(&name, keys[0], r#""\ud83c\udf0d""#);
    let input = [
      INIT,
      READY,
      &invoke(lap, keys[0], "0"),
      &invoke(&name, keys[0], "0"),
      &invoke(&name, "!unknown", "\"\""),
      &good.replace("\"id\":9,", ""),
      &good,
      &good,
      &good,
      PING,
    ]
    .join("\n");
    let mut calls = 0;
    let out = exchange(input.as_bytes(), &mut |method, args| {
      assert_eq!(method, lap);
      assert_eq!(args, Args::from([(keys[0].to_owned(), "🌍".into())]));
      calls += 1;
      match calls {
        1 => Ok("{\n\"ok\":true}".into()),
        2 => Err("{\"error\":true}".into()),
        _ => Ok(quote(&"x".repeat(RESPONSE))),
      }
    });
    assert_eq!(calls, 3);
    assert_eq!(out.len(), 8);
    assert_eq!(code(&out[1]), "-32602");
    for i in [2, 3, 5] {
      assert!(out[i].contains(r#""isError":true"#));
    }
    assert!(out[4].contains(&quote("{\n\"ok\":true}")));
    assert!(out[5].contains(&quote("{\"error\":true}")));
    assert_eq!(code(&out[6]), "-32603");
    assert_eq!(field(&out[7], "result"), Value::Object(Object::new()));
  }

  #[test]
  fn fragmented_lines_resynchronize_under_load() {
    let mut input = PING.as_bytes().to_vec();
    input.resize(json::LIMIT, b' ');
    input.extend_from_slice(b"\r\n\xff\n");
    input.extend_from_slice(PING.as_bytes());
    input.resize(input.len() + json::LIMIT * 16, b' ');
    input.push(b'\n');
    for _ in 0..1024 {
      input.extend_from_slice(PING.as_bytes());
      input.push(b'\n');
    }
    let out = exchange(&input, &mut no_call);
    assert_eq!(out.len(), 1027);
    assert_eq!(code(&out[1]), "-32700");
    assert_eq!(code(&out[2]), "-32700");
    assert!(
      out[3..]
        .iter()
        .all(|line| line == &out[0] && line.len() < 100)
    );
    assert_eq!(field(&out[0], "result"), Value::Object(Object::new()));
  }
}
