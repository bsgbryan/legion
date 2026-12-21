// SPDX-License-Identifier: MIT OR Apache-2.0
//! Public discovery, rejection, resource and recovery checks.
use legion_composition::{catalog::*, *};
use std::time::{Duration, Instant};

fn definition(name: &str) -> Composition<'_> {
  Composition {
    name,
    intent: "exercise public contract",
    cost: Cost { bytes: 4, work: 1 },
    assurance: Assurance { evidence: vec!["test"], ..Default::default() },
    ..Default::default()
  }
}
fn entry<'a>(d: &'a Composition<'a>, effect: &'a str) -> Entry<'a> {
  let mut e = Entry::new("game", d);
  e.claims = Claims {
    deterministic: true,
    origin: "test",
    targets: vec![Target::Native],
    effects: vec![effect],
    code_bytes: Some(10),
    ..Default::default()
  };
  e
}
fn context<'a>(entries: &[Entry<'a>]) -> Context<'a> {
  Context {
    target: Target::Native,
    reviewed: entries.iter().map(Entry::key).collect(),
    linked: vec![],
    permissions: vec![],
    code_budget: 50,
    environment: Environment { budget: Cost { bytes: 12, work: 4 }, ..Default::default() },
  }
}
fn need() -> Need<'static> {
  Need { effects: vec!["boost"], ..Default::default() }
}

#[test]
fn private_entries_do_not_affect_search_errors_or_plans() {
  let d = definition("Boost");
  let mut entries = [entry(&d, "boost"), entry(&d, "boost")];
  entries[0].scope = "secret";
  entries[0].aliases = vec!["classified", "classified"];
  let view = Catalog::build(&entries, &["game"]).unwrap();
  assert!(view.search(&Query { term: Some("classified"), ..Default::default() }).unwrap().is_empty());
  assert!(view.search(&Query { scope: Some("secret"), ..Default::default() }).unwrap().is_empty());
  let report = view.propose(&need(), &context(&entries), Limits::default()).unwrap();
  assert_eq!((report.visits, report.attempts, report.solutions.len()), (1, 1, 1));
  assert_eq!(Catalog::build(&entries, &["secret"]).unwrap_err().reason, "duplicate name");
  entries[0].aliases.clear();
  let both = Catalog::build(&entries, &["secret", "game"]).unwrap();
  assert_eq!(both.named("Boost").unwrap_err().reason, "ambiguous entry");
}

#[test]
fn hard_constraints_precede_incremental_ranking() {
  let fast = definition("fast");
  let mut small = definition("small");
  small.cost.work = 2;
  let mut entries = [entry(&small, "boost"), entry(&fast, "boost")];
  for _ in 0..2 {
    entries.reverse();
    let view = Catalog::build(&entries, &["game"]).unwrap();
    let mut ctx = context(&entries);
    ctx.linked.push(("game", "small"));
    let top = |ctx: &Context, priority| {
      let report = view.propose(&need(), ctx, Limits { priority, ..Default::default() }).unwrap();
      report.solutions[0].roots[0].1
    };
    assert_eq!(top(&ctx, Priority::Runtime), "fast");
    assert_eq!(top(&ctx, Priority::Footprint), "small");
    ctx.code_budget = 0;
    assert_eq!(top(&ctx, Priority::Runtime), "small");
    ctx.environment.budget.work = 1;
    let none = view.propose(&need(), &ctx, Limits::default()).unwrap();
    assert!(none.solutions.is_empty());
    assert_eq!(none.rejected[0].1.subject, "code");
    assert_eq!(none.rejected[1].1.subject, "work");
  }
}

#[test]
fn no_silent_fallback_for_missing_facts_or_authority() {
  let d = definition("Boost");
  let entries = [entry(&d, "boost")];
  let ctx = context(&entries);
  for (field, reason, subject) in [
    (0, "missing evidence", "Boost"),
    (1, "determinism unconfirmed", "Boost"),
    (2, "unknown code cost", "Boost"),
    (3, "permission required", "storage"),
    (4, "unsupported target", "Boost"),
  ] {
    let mut altered = entries.clone();
    let c = &mut altered[0].claims;
    match field {
      0 => c.origin = "",
      1 => c.deterministic = false,
      2 => c.code_bytes = None,
      3 => c.permissions.push("storage"),
      _ => c.targets.clear(),
    }
    let view = Catalog::build(&altered, &["game"]).unwrap();
    let report = view.propose(&need(), &ctx, Limits::default()).unwrap();
    assert_eq!(report.rejected.len(), 1);
    let err = &report.rejected[0].1;
    assert_eq!((err.reason, err.subject.as_str()), (reason, subject));
    assert!(report.solutions.is_empty() && report.partial.is_empty());
  }
}

#[test]
fn dependency_cycles_and_repeated_costs() {
  let mut a = definition("parent");
  let mut b = definition("child");
  for name in ["one", "two"] {
    a.parts.push(Part { name, target: "child", ..Default::default() });
  }
  b.parts.push(Part { name: "loop", target: "parent", ..Default::default() });
  let roots = [("game", "parent")];
  let cyclic = [entry(&a, "boost"), entry(&b, "timer")];
  let view = Catalog::build(&cyclic, &["game"]).unwrap();
  assert_eq!(view.assess(&roots, &need(), &context(&cyclic)).unwrap_err().reason, "composition cycle");
  b.parts.clear();
  let mut entries = [entry(&a, "boost"), entry(&b, "timer")];
  let view = Catalog::build(&entries, &["game"]).unwrap();
  let ok = view.assess(&roots, &need(), &context(&entries)).unwrap();
  assert_eq!((ok.cost.bytes, ok.cost.work, ok.code_bytes), (12, 3, 20));
  let forbidden = Need { forbidden: vec!["timer"], ..need() };
  assert_eq!(view.assess(&roots, &forbidden, &context(&entries)).unwrap_err().reason, "conflicting effect");
  entries[0].claims.code_bytes = Some(u64::MAX);
  let view = Catalog::build(&entries, &["game"]).unwrap();
  let mut ctx = context(&entries);
  ctx.code_budget = u64::MAX;
  assert_eq!(view.assess(&roots, &need(), &ctx).unwrap_err().reason, "cost overflow");
}

#[test]
fn no_double_application_or_invented_atomicity() {
  let a = definition("a");
  let b = definition("b");
  let mut entries = [entry(&a, "boost"), entry(&b, "boost")];
  entries[1].claims.effects.push("save");
  let view = Catalog::build(&entries, &["game"]).unwrap();
  let ctx = context(&entries);
  let mut request = Need { effects: vec!["boost", "save"], ..Default::default() };
  let limits = Limits { width: 2, ..Default::default() };
  let report = view.propose(&request, &ctx, limits).unwrap();
  assert_eq!(report.solutions.len(), 1);
  assert_eq!(report.solutions[0].roots, [("game", "b")]);
  assert_eq!(report.rejected[0].1.reason, "overlapping effect");
  request.group = Some(Support { actions: vec!["boost", "save"], failure: Failure::Atomic });
  let report = view.propose(&request, &ctx, limits).unwrap();
  assert!(report.solutions.is_empty());
  assert_eq!(report.attempts, 2);
  assert!(report.rejected.iter().all(|(_, d)| d.reason == "group mismatch"));
}

#[test]
fn three_way_planning_has_exact_limits_and_deterministic_recovery() {
  let defs = [definition("c"), definition("a"), definition("b")];
  let entries: Vec<_> = defs.iter().map(|d| entry(d, d.name)).collect();
  let view = Catalog::build(&entries, &["game"]).unwrap();
  let ctx = context(&entries);
  let request = Need { effects: vec!["a", "b", "c"], ..Default::default() };
  for _ in 0..100 {
    for (visits, attempts, width) in [(2, 7, 3), (3, 6, 3), (3, 7, 2), (3, 7, 3)] {
      let report =
        view.propose(&request, &ctx, Limits { visits, attempts, width, ..Default::default() }).unwrap();
      assert!(report.visits <= visits && report.attempts <= attempts);
      let complete = visits == 3 && attempts == 7 && width == 3;
      assert_eq!(report.incomplete, !complete);
      assert_eq!(report.solutions.len(), usize::from(complete));
      if complete {
        assert_eq!(report.solutions[0].roots, [("game", "a"), ("game", "b"), ("game", "c")]);
      }
    }
  }
}

#[test]
fn large_authorized_index_budget() {
  let names: Vec<_> = (0..10_000).map(|i| format!("item{i}")).collect();
  let defs: Vec<_> = names.iter().map(|s| definition(s)).collect();
  let entries: Vec<_> = defs.iter().map(|d| entry(d, "boost")).collect();
  let start = Instant::now();
  let view = Catalog::build(&entries, &["game"]).unwrap();
  let build = start.elapsed();
  let start = Instant::now();
  for name in &names {
    let hits =
      view.search(&Query { term: Some(name), effects: vec!["boost"], ..Default::default() }).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].0.definition.name, name);
  }
  let search = start.elapsed();
  let payload = view.index_payload_bytes();
  eprintln!("10k entries: build {build:?}, 10k searches {search:?}, index payload {payload} bytes");
  assert!(build < Duration::from_secs(5) && search < Duration::from_secs(5));
  assert!(payload < 4 * 1024 * 1024);
  let ctx = context(&entries);
  let bounded =
    view.propose(&need(), &ctx, Limits { visits: 16, attempts: 8, ..Default::default() }).unwrap();
  assert_eq!((bounded.visits, bounded.attempts, bounded.incomplete), (16, 8, true));
  assert_eq!(view.search(&Query { effects: vec!["boost"], ..Default::default() }).unwrap().len(), 10_000);
}
