// SPDX-License-Identifier: MIT OR Apache-2.0
//! Shared local LAP dispatcher. Only the terminal frontend can publish.
use crate::{
  json::{self, Value, quote},
  snapshot,
};
use legion_authoring::{
  composition::{
    catalog::{Limits, Need, Query, Target},
    decode,
    game::Scalar,
    identity::Id,
    manifest,
    source::Document,
  },
  decisions::Intent,
  project::{self, Profile},
  proposal::{Edit, Proposal},
  *,
};
use std::path::Path;

const EDIT: &[&str] = &[
  "intent",
  "file",
  "section",
  "key",
  "value",
  "alias",
  "append",
  "decision",
  "update_lock",
  "question",
  "assumption",
  "convention",
  "default",
];
pub(crate) const TOOLS: &[(&str, &str, &[&str])] = &[
  ("project.capabilities", "List LAP v1 operations; publication is unavailable over MCP", &[]),
  ("design.packet", "Export public design-1 cards and execution facts, never project content", &[]),
  ("design.review", "Review proposed effects, not English or authorization", &["intent", "effects", "alternative", "budget", "target"]),
  ("project.inspect", "Inspect game, tick rate, and selected occurrences", &[]),
  ("project.status", "Validate the lock, decisions and both target plans", &[]),
  (
    "catalog.search",
    "Exact name, alias or capability term. Optional effect filter and page size 1..64",
    &["term", "effect", "limit", "cursor"],
  ),
  ("catalog.inspect", "Inspect a village contract by name", &["name"]),
  ("catalog.consumers", "Find selected uses of a package or variant by durable id", &["id"]),
  (
    "catalog.assess",
    "Check one named candidate; effects comma-separated, roles and values JSON objects",
    &["name", "effects", "roles", "values", "target"],
  ),
  (
    "reuse.plan",
    "Plan independent requested effects; roles and values JSON objects. No new code",
    &["effects", "roles", "values", "target", "width", "attempts"],
  ),
  (
    "change.propose",
    "Preview a local edit. Supply intent, file, section, key and source literal value; or alias, append or decision. No writes",
    EDIT,
  ),
  ("change.inspect", "Review the pending session proposal by proposal ID", &["proposal"]),
  ("change.validate", "Recheck the pending proposal against current files and intent", &["proposal"]),
  ("change.discard", "Forget the pending proposal, without writing any files", &["proposal"]),
  ("change.history", "Read accepted decision records with optional pagination", &["limit", "cursor"]),
  ("lock.inspect", "Return canonical accepted package records", &[]),
  ("lock.propose_update", "Show exact changed pins and transitive consumers without applying", &[]),
  ("manifest.build", "Build the accepted LG26 manifest in memory and return hex", &[]),
  ("manifest.verify", "Check submitted hex bytes against a fresh accepted build", &["hex"]),
  ("target.assess", "Inspect a checked native or wasm plan", &["target"]),
  ("build.plan", "List selected implementations by instance", &[]),
  ("build.estimate", "Estimate simulation and state bytes, rules and packages", &[]),
  ("build.explain", "Explain the selected implementation for one instance ID", &["id"]),
  ("build.compare", "Compare a crystal amount (decimal 1..100) without applying it", &["amount"]),
  ("artifact.inspect", "Return the generated simulation Rust source in memory", &[]),
  ("artifact.verify", "Compare exact Rust source text without reading a path or executing it", &["rust"]),
];
fn required<'a>(a: &'a Row, k: &str) -> Result<&'a str> {
  a.get(k)
    .filter(|s| !s.trim().is_empty())
    .map(String::as_str)
    .ok_or_else(|| Diagnostic::new("request.missing", "required argument", k))
}
fn number(a: &Row, k: &str, default: usize, max: usize) -> Result<usize> {
  match a.get(k) {
    None => Ok(default),
    Some(s) => s
      .parse()
      .ok()
      .filter(|n| *n <= max)
      .ok_or_else(|| Diagnostic::new("request.invalid", "invalid bound", k)),
  }
}
fn target(a: &Row) -> Result<Target> {
  match a.get("target").map(String::as_str) {
    None | Some("native") => Ok(Target::Native),
    Some("wasm") => Ok(Target::Wasm),
    _ => Err("unknown target".into()),
  }
}
fn check(op: &str, args: &Row) -> Result<()> {
  let allowed = TOOLS
    .iter()
    .find(|t| t.0 == op)
    .ok_or_else(|| Diagnostic::new("protocol.unknown", "unknown operation", op))?
    .2;
  if args.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>() > REQUEST_LIMIT {
    return Err("request limit".into());
  }
  for key in args.keys() {
    if !allowed.contains(&key.as_str()) {
      return Err(Diagnostic::new("request.invalid", "unknown argument", key));
    }
  }
  Ok(())
}
fn object(a: &Row, key: &str) -> Result<json::Object> {
  match a.get(key) {
    None => Ok(Default::default()),
    Some(text) => json::parse(text)
      .and_then(|v| v.object().cloned())
      .ok_or_else(|| Diagnostic::new("request.invalid", "expected JSON object", key)),
  }
}
fn choice(s: &str) -> Result<Scalar> {
  if s.contains(['\n', '\r']) {
    return Err("expected one literal".into());
  }
  let d = Document::parse("argument", &format!("[game]\nx={s}"))?;
  Ok(Scalar::from(d.get("game", "x").ok_or("missing literal")?))
}
pub(crate) fn edits(a: &Row) -> Result<(Intent, Vec<Edit>)> {
  check("change.propose", a)?;
  let field = |key: &str| a.get(key).cloned().into_iter().collect();
  let intent = Intent {
    requirements: vec![required(a, "intent")?.into()],
    defaults: field("default"),
    conventions: field("convention"),
    assumptions: field("assumption"),
    questions: field("question"),
  };
  let mut edits = vec![];
  if ["file", "section", "key", "value", "alias", "append"].iter().any(|k| a.contains_key(*k)) {
    let file = required(a, "file")?.to_string();
    let edit = if let Some(block) = a.get("append") {
      if ["key", "value", "alias", "section"].iter().any(|k| a.contains_key(*k)) {
        return Err("ambiguous edit".into());
      }
      Edit::Append(file, block.clone())
    } else {
      let section = required(a, "section")?.into();
      if let Some(alias) = a.get("alias") {
        if a.contains_key("key") || a.contains_key("value") {
          return Err("ambiguous edit".into());
        }
        Edit::Rename(file, section, alias.clone())
      } else {
        Edit::Set(file, section, required(a, "key")?.into(), choice(required(a, "value")?)?)
      }
    };
    edits.push(edit);
  }
  if let Some(r) = a.get("decision") {
    edits.push(Edit::Decision(r.clone()));
  }
  if let Some(update) = a.get("update_lock") {
    if update != "true" {
      return Err("expected true".into());
    }
    edits.push(Edit::UpdateLock);
  }
  Ok((intent, edits))
}
fn row<const N: usize>(fields: [(&str, String); N]) -> Row {
  fields.into_iter().map(|(k, v)| (k.into(), v)).collect()
}
fn summary(id: u64, p: &Proposal) -> Vec<Row> {
  let before = p.before();
  let after = p.after();
  let mut rows = vec![row([
    ("proposal", id.to_string()),
    ("intent", p.intent().requirements.join("\n")),
    ("questions", p.intent().questions.join("\n")),
    ("assumptions", p.intent().assumptions.join("\n")),
    ("conventions", p.intent().conventions.join("\n")),
    ("defaults", p.intent().defaults.join("\n")),
    ("class", format!("{:?}", p.class())),
    ("approval", "independent terminal review".into()),
    ("affected", p.consumers().iter().map(Id::to_string).collect::<Vec<_>>().join(",")),
    ("bytes_before", before.map_or_else(|| "unknown".into(), |b| b.game.cost.bytes.to_string())),
    ("work_before", before.map_or_else(|| "unknown".into(), |b| b.game.cost.work.to_string())),
    ("bytes_after", after.game.cost.bytes.to_string()),
    ("work_after", after.game.cost.work.to_string()),
    ("code_before", before.map_or_else(|| "unknown".into(), |b| b.plans[0].code_bytes.to_string())),
    ("code_after", after.plans[0].code_bytes.to_string()),
    ("targets", "native,wasm".into()),
    ("lock_changed", (p.base()["Game.lock"] != p.proposed()["Game.lock"]).to_string()),
  ])];
  for h in p.changes() {
    rows.push(row([
      ("file", h.file),
      ("line", h.line.to_string()),
      ("removed", h.removed),
      ("added", h.added),
    ]));
  }
  rows
}
fn plan(profile: &Profile<'_>, a: &Row, single: bool) -> Result<Vec<Row>> {
  let roles = object(a, "roles")?;
  let values = object(a, "values")?;
  let mut need =
    Need { effects: required(a, "effects")?.split(',').map(str::trim).collect(), ..Default::default() };
  for (k, v) in &roles {
    need.roles.push((k, v.text().ok_or("expected participant string")?));
  }
  for (k, v) in &values {
    need.values.push((
      k,
      match v {
        Value::Number(n) => composition::Value::Number(n.parse().map_err(|_| "expected i64")?),
        Value::Text(t) => composition::Value::Choice(t),
        Value::Bool(b) => composition::Value::Flag(*b),
        _ => return Err("expected scalar".into()),
      },
    ));
  }
  let ctx = profile.context(target(a)?);
  profile.catalog(|catalog| {
    if single {
      let entry = catalog.named(required(a, "name")?)?;
      let assessment = catalog
        .assess(&[entry.key()], &need, &ctx)
        .map_err(|d| Diagnostic::new("compatibility.rejected", d.reason, d.subject))?;
      return Ok(vec![row([
        ("name", entry.definition.name.into()),
        ("missing", assessment.missing.join(",")),
        ("configured", assessment.configured.to_string()),
        ("work", assessment.cost.work.to_string()),
        ("bytes", assessment.cost.bytes.to_string()),
        ("code_bytes", assessment.code_bytes.to_string()),
      ])]);
    }
    let r = catalog.propose(
      &need,
      &ctx,
      Limits {
        width: number(a, "width", 1, 4)?,
        attempts: number(a, "attempts", 64, 256)?,
        ..Default::default()
      },
    )?;
    let mut rows = vec![row([
      ("incomplete", r.incomplete.to_string()),
      ("attempts", r.attempts.to_string()),
      ("solutions", r.solutions.len().to_string()),
      ("requested", need.effects.join(",")),
    ])];
    for p in r.solutions.into_iter().chain(r.partial) {
      rows.push(row([
        ("roots", p.roots.iter().map(|k| k.1).collect::<Vec<_>>().join(",")),
        ("missing", p.assessment.missing.join(",")),
        ("configured", p.assessment.configured.to_string()),
        ("work", p.assessment.cost.work.to_string()),
        ("bytes", p.assessment.cost.bytes.to_string()),
        ("code_bytes", p.assessment.code_bytes.to_string()),
      ]));
    }
    for (roots, d) in r.rejected {
      rows.push(row([
        ("roots", roots.iter().map(|k| k.1).collect::<Vec<_>>().join(",")),
        ("rejected", d.reason.into()),
        ("subject", d.subject),
      ]));
    }
    Ok(rows)
  })
}

#[derive(Default)]
pub(crate) struct Session {
  sequence: u64,
  pending: Option<(u64, Proposal)>,
  cursor: Option<(u64, Files, String, Row, usize)>,
}
impl Session {
  fn next(&mut self) -> Result<u64> {
    self.sequence = self.sequence.checked_add(1).ok_or("session exhausted")?;
    Ok(self.sequence)
  }
  fn paginate(&mut self, files: &Files, op: &str, a: &Row, rows: Vec<Row>) -> Result<Vec<Row>> {
    let mut query = a.clone();
    let token = query.remove("cursor");
    let offset = if let Some(token) = token {
      let Some((id, base, operation, filter, start)) = &self.cursor else {
        return Err("unknown cursor".into());
      };
      if token != id.to_string() || files != base || op != operation || query != *filter {
        return Err(Diagnostic::new("conflict.stale", "query or project changed", "cursor"));
      }
      *start
    } else {
      0
    };
    let mut result = page(
      rows,
      self.sequence,
      Some(Cursor { revision: self.sequence, offset }),
      number(a, "limit", 32, 64)?,
    )?;
    if let Some(next) = result.next {
      let id = self.next()?;
      self.cursor = Some((id, files.clone(), op.into(), query, next.offset));
      result.items.push(row([("next_cursor", id.to_string())]));
    } else {
      self.cursor = None;
    }
    Ok(result.items)
  }
  pub(crate) fn dispatch(&mut self, root: &Path, op: &str, a: &Row) -> Result<Vec<Row>> {
    check(op, a)?;
    if op == "project.capabilities" {
      return Ok(
        TOOLS
          .iter()
          .map(|(name, desc, args)| {
            row([
              ("operation", name.to_string()),
              ("description", desc.to_string()),
              ("arguments", args.join(",")),
            ])
          })
          .collect(),
      );
    }
    if op == "design.packet" {
      let mut cards = design::cards()?;
      cards.extend(design::execution());
      return Ok(cards);
    }
    let files = snapshot(root)?;
    if matches!(
      op,
      "build.plan"
        | "build.estimate"
        | "build.explain"
        | "build.compare"
        | "artifact.inspect"
        | "artifact.verify"
    ) {
      return legion_compiler::report(&files, op, a);
    }
    project::with_village(|profile| match op {
      "design.review" => {
        profile.inspect(&files)?;
        let mut report = design::review(a)?;
        let history = decisions::history(files.get("Decisions.lap").map_or("", String::as_str))?;
        let retired: std::collections::BTreeSet<_> = history.iter().map(|r| &r["supersedes"]).collect();
        let ids = history.iter().filter(|r| !retired.contains(&r["id"]))
          .map(|r| r["id"].as_str()).collect::<Vec<_>>().join(",");
        if ids.len() > 4096 {
          return Err(Diagnostic::new("resource.limit", "active decision IDs exceed 4096 bytes", "Decisions.lap"));
        }
        report[0].insert("active_decisions".into(), ids);
        Ok(report)
      }
      "catalog.search" => {
        let rows = profile.catalog(|c| {
          let q = Query {
            term: a.get("term").map(String::as_str),
            effects: a.get("effect").map(String::as_str).into_iter().collect(),
            ..Default::default()
          };
          Ok(
            c.search(&q)?
              .iter()
              .map(|(e, reason)| {
                row([
                  ("scope", e.scope.into()),
                  ("name", e.definition.name.into()),
                  ("match", format!("{reason:?}")),
                  ("intent", e.definition.intent.into()),
                ])
              })
              .collect(),
          )
        })?;
        self.paginate(&files, op, a, rows)
      }
      "catalog.inspect" => profile.catalog(|c| {
        let e = c.named(required(a, "name")?)?;
        let b = profile.bindings.iter().find(|b| b.entry.key() == e.key()).ok_or("unknown entry")?;
        Ok(vec![row([
          ("name", e.definition.name.into()),
          ("id", b.pin.id.to_string()),
          ("revision", b.pin.revision.0.to_string()),
          ("implementation", b.pin.implementation.0.to_string()),
          ("contract", format!("{:?}", e.definition)),
          ("effects", e.claims.effects.join(",")),
          ("parameters", e.definition.parameters.iter().map(|p| p.name).collect::<Vec<_>>().join(",")),
          ("roles", e.definition.roles.join(",")),
          ("origin", e.claims.origin.into()),
          ("evidence", e.definition.assurance.evidence.join(",")),
          ("claims", format!("{:?}", e.claims)),
        ])])
      }),
      "catalog.assess" | "reuse.plan" => plan(profile, a, op == "catalog.assess"),
      "catalog.consumers" => Ok(
        profile
          .inspect(&files)?
          .consumers(required(a, "id")?.parse()?)?
          .iter()
          .map(|id| row([("instance", id.to_string())]))
          .collect(),
      ),
      "lock.inspect" => {
        Ok(project::lock(&files)?.render().lines().map(|s| row([("record", s.into())])).collect())
      }
      "lock.propose_update" => {
        let u = profile.update(&files)?;
        Ok(vec![row([
          ("changed", u.changed.iter().map(Id::to_string).collect::<Vec<_>>().join(",")),
          ("consumers", u.consumers.iter().map(Id::to_string).collect::<Vec<_>>().join(",")),
          ("lock", u.lock.render()),
        ])])
      }
      "change.history" => {
        let records = decisions::history(files.get("Decisions.lap").map_or("", String::as_str))?;
        self.paginate(&files, op, a, records)
      }
      "change.propose" => {
        let (intent, edits) = edits(a)?;
        let proposal = profile.propose(&files, intent, edits)?;
        let id = self.next()?;
        let rows = summary(id, &proposal);
        if render(&rows).len() > RESPONSE_LIMIT / 2 {
          return Err("proposal response limit".into());
        }
        self.pending = Some((id, proposal));
        Ok(rows)
      }
      "change.inspect" | "change.validate" | "change.discard" => {
        let (id, proposal) = self.pending.as_ref().ok_or("no pending proposal")?;
        if required(a, "proposal")? != id.to_string() {
          return Err("unknown proposal".into());
        }
        if op == "change.discard" {
          self.pending = None;
          return Ok(vec![row([("status", "discarded".into())])]);
        }
        proposal.validate(profile, &files)?;
        if op == "change.validate" {
          proposal.intent().ready().map_err(|s| Diagnostic::new("intent.unresolved", s, "proposal"))?;
        }
        Ok(summary(*id, proposal))
      }
      _ => {
        let inspection = profile.inspect(&files)?;
        let game = &inspection.game;
        match op {
          "target.assess" => {
            let plan = &inspection.plans[usize::from(target(a)? == Target::Wasm)];
            Ok(vec![row([
              ("target", format!("{:?}", plan.target)),
              ("code_bytes", plan.code_bytes.to_string()),
              ("packages", plan.packages.len().to_string()),
            ])])
          }
          "manifest.build" => {
            let bytes = manifest::encode(game)?;
            if bytes.len() > RESPONSE_LIMIT / 2 - 128 {
              return Err("manifest response limit".into());
            }
            Ok(vec![row([("hex", bytes.iter().map(|b| format!("{b:02x}")).collect())])])
          }
          "manifest.verify" => {
            let hex = required(a, "hex")?;
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) || !hex.len().is_multiple_of(2) {
              return Err("invalid hex".into());
            }
            let bytes = (0..hex.len())
              .step_by(2)
              .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| "invalid hex"))
              .collect::<std::result::Result<Vec<_>, _>>()?;
            decode::checked(&bytes, game)?;
            Ok(vec![row([("status", "verified".into())])])
          }
          _ => {
            let mut rows = vec![row([
              ("game", game.id.to_string()),
              ("tick", game.tick.to_string()),
              ("instances", game.occurrences.len().to_string()),
              ("bytes", game.cost.bytes.to_string()),
              ("work", game.cost.work.to_string()),
              ("targets", "native,wasm".into()),
            ])];
            if op == "project.inspect" {
              let source = project::sources(&files)?;
              for (id, (module, section)) in source.locations {
                rows.push(row([("id", id.to_string()), ("module", module), ("section", section)]));
              }
            }
            Ok(rows)
          }
        }
      }
    })
  }
}

pub(crate) fn render(rows: &[Row]) -> String {
  let body = rows
    .iter()
    .map(|row| {
      let fields =
        row.iter().map(|(k, v)| format!("{}:{}", quote(k), quote(v))).collect::<Vec<_>>().join(",");
      format!("{{{fields}}}")
    })
    .collect::<Vec<_>>()
    .join(",");
  format!("{{\"lap\":1,\"rows\":[{body}]}}")
}
pub(crate) fn failure(d: &Diagnostic) -> String {
  format!(
    "{{\"lap\":1,\"code\":{},\"message\":{},\"subject\":{}}}",
    quote(d.code),
    quote(&d.message),
    quote(&d.subject)
  )
}
