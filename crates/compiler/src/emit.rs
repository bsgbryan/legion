// SPDX-License-Identifier: MIT OR Apache-2.0
//! Only closed templates, checked numeric literals and compiler-owned field names enter Rust.
use super::{Plan, Slot};
use std::fmt::Write;

impl Plan {
  /// Emit a deterministic portable simulation. No project text, I/O or compilation.
  pub fn rust(&self) -> String {
    let layout = self.layout();
    let mut code = String::from(
      "// SPDX-License-Identifier: MIT OR Apache-2.0\n//! Generated Legion village simulation.\n#![no_std]\n#![forbid(unsafe_code)]\n",
    );
    let mut initial = String::new();
    let mut read = String::new();
    let mut rules = vec![];
    let mut mask = 0u32;
    code.push_str("/// Single-owner, fixed-capacity state.\n#[repr(C)]\npub struct Simulation {\n");
    for (name, value) in &layout.fields {
      writeln!(code, "  {name}: u32,").unwrap();
      write!(initial, "{name}: {value}, ").unwrap();
      let index = [
        "tick",
        "health",
        "maximum",
        "present",
        "saved",
        "keys1",
        "locked1",
        "keys2",
        "locked2",
        "until",
        "gold",
        "till",
        "durability",
        "keys3",
        "locked3",
      ]
      .iter()
      .position(|field| *field == name)
      .unwrap();
      let index = if index >= 13 { index + 3 } else { index };
      writeln!(read, "      {index} => self.{name},").unwrap();
    }
    for item in &self.uses {
      match item.slot {
        Slot::Gem => {
          mask |= 1 | 128 | 256;
          code.push_str("  amount: u32,\n");
          initial.push_str("amount, ");
          rules.push("self.input & 1 != 0 && legion_gameplay::collect(&mut self.maximum, &mut self.present, &mut self.saved, self.amount, self.input & 128 == 0)".to_string());
          // The previous rule alone can emit a collection event for the single crystal.
          rules.push(
            "self.input & 256 == 0 && self.count != 0 && (self.events >> (4 * (self.count - 1))) == 1"
              .to_string(),
          );
        }
        Slot::Gate(n) => {
          mask |= 1 << n;
          rules.push(format!(
            "self.input & {} != 0 && legion_gameplay::unlock(&mut self.keys{n}, &mut self.locked{n}, true)",
            1 << n
          ));
        }
        Slot::Boost(ticks) => {
          mask |= 16;
          rules.push("legion_gameplay::expire(&mut self.until, self.tick)".into());
          rules.push(format!(
            "self.input & 16 != 0 && legion_gameplay::drink(&mut self.until, self.tick, {ticks})"
          ));
        }
        Slot::Shop => {
          mask |= 32 | 64;
          rules.push("self.input & 32 != 0 && legion_gameplay::repair(&mut self.gold, &mut self.till, &mut self.durability, self.input & 64 != 0, true)".into());
        }
      }
    }
    let events: Vec<u32> = self
      .uses
      .iter()
      .flat_map(|u| match u.slot {
        Slot::Gem => vec![1, 2],
        Slot::Gate(1) => vec![3],
        Slot::Gate(2) => vec![4],
        Slot::Gate(_) => vec![8],
        Slot::Boost(_) => vec![5, 6],
        Slot::Shop => vec![7],
      })
      .collect();
    assert_eq!(rules.len(), layout.rules);
    assert_eq!(rules.len(), events.len());
    let mut schedule = String::new();
    for (i, (rule, event)) in rules.iter().zip(events).enumerate() {
      writeln!(
        schedule,
        "      {} => if {rule} {{ self.events |= {event} << (4 * self.count); self.count += 1; }},",
        i + 1
      )
      .unwrap();
    }
    if rules.is_empty() {
      schedule.push_str("      1 => (),\n");
    }
    let check =
      if self.amount > 0 { "if !(1..=100).contains(&amount) { return None; }" } else { "let _ = amount;" };
    let size = layout.simulation_bytes;
    let turns = rules.len().max(1);
    let speed = if mask & 16 != 0 {
      "/// Completed movement speed, rounded down.\n  pub fn speed(&self, base:u32)->Option<u32> { if self.cursor != 0 { return None; } legion_gameplay::speed(base,self.until,self.tick) }"
    } else {
      ""
    };
    writeln!(code,r#"  input: u32, cursor: u32, events: u32, count: u32,
}}
const _: () = assert!(core::mem::size_of::<Simulation>() == {size} && core::mem::align_of::<Simulation>() == 4);
impl Simulation {{
  /// Install the approved content value once, before the first tick.
  pub fn new(amount: u32) -> Option<Self> {{
    {check}
    Some(Self {{ {initial}input: 0, cursor: 0, events: 0, count: 0 }})
  }}
  /// Reject busy, exhausted or unsupported input without consuming time.
  pub fn submit(&mut self, input: u32) -> bool {{
    if self.cursor != 0 || input & !{mask}u32 != 0 || self.tick == u32::MAX {{ return false; }}
    self.tick += 1;
    self.input = input;
    self.cursor = 1;
    self.events = 0;
    self.count = 0;
    true
  }}
  /// One rule at most. True means complete or already idle.
  pub fn step(&mut self) -> bool {{
    match self.cursor {{
{schedule}      _ => return true,
    }}
    if self.cursor == {turns} {{ self.cursor = 0; true }} else {{ self.cursor += 1; false }}
  }}
  {speed}
  /// Completed logical word only. Missing components read zero; invalid indices return None.
  pub fn read(&self, index: u32) -> Option<u32> {{
    if self.cursor != 0 || index >= 18 {{ return None; }}
    Some(match index {{
{read}      13 => self.count, 14 => self.events, 15 => {turns} - 1,
      _ => 0,
    }})
  }}
}}

/// Stateless conformance probe, not the production host ABI.
pub fn probe(index: u32, amount: u32) -> u32 {{
  if index >= 1003 * 16 {{ return u32::MAX; }}
  let Some(mut sim) = Simulation::new(amount) else {{ return u32::MAX; }};
  let mut pending = 0;
  for tick in 1..=index / 16 + 1 {{
    let input = match tick {{ 1 | 2 => 127, 502 => 16, _ => 0 }} & {mask};
    if !sim.submit(input) {{ return u32::MAX; }}
    pending = 0;
    while !sim.step() {{ pending += 1; }}
  }}
  if index % 16 == 15 {{ pending }} else {{ sim.read(index % 16).unwrap() }}
}}
#[test]
fn bounded_turns_and_rejection() {{
  let mut sim = Simulation::new(10).unwrap();
  assert!(!sim.submit(u32::MAX));
  assert_eq!(sim.read(0),Some(0));
  assert!(sim.submit(0));
  for turn in 1..={turns} {{
    assert!(!sim.submit(0));
    assert_eq!(sim.read(0),None);
    assert_eq!(sim.step(),turn == {turns});
  }}
  assert_eq!(sim.read(0),Some(1));
  assert!(sim.step());
  sim.tick = u32::MAX;
  assert!(!sim.submit(0));
  assert_eq!(sim.read(0),Some(u32::MAX));
}}"#).unwrap();
    if self.amount > 0 {
      code.push_str(
        r#"
#[test]
fn capacity_then_retry_without_presentation() {
  let mut sim = Simulation::new(20).unwrap();
  for (input, expected) in [(129,(10,1,0,0)), (257,(30,0,1,1)), (1,(30,0,1,0))] {
    assert!(sim.submit(input));
    while !sim.step() { assert!(sim.read(2).is_none()); }
    assert_eq!((sim.maximum, sim.present, sim.saved, sim.events), expected);
    assert_eq!(sim.health, 3);
  }
}
"#,
      );
    }
    if mask & 16 != 0 {
      code.push_str(
        r#"
#[test]
fn speed_changes_only_on_completed_ticks() {
  let mut sim = Simulation::new(10).unwrap();
  assert_eq!(sim.speed(100),Some(100));
  assert!(sim.submit(16));
  while !sim.step() { assert_eq!(sim.speed(100), None); }
  assert_eq!(sim.speed(100),Some(125));
  let deadline = sim.until;
  while sim.tick < deadline {
    assert!(sim.submit(0));
    while !sim.step() {}
  }
  assert_eq!(sim.speed(100),Some(100));
  assert_eq!(sim.until,0);
}
"#,
      );
    }
    if mask & 32 != 0 {
      code.push_str(
        r#"
#[test]
fn closed_and_overflowing_shop_never_charges() {
  let mut sim = Simulation::new(10).unwrap();
  for (input, till) in [(32,0), (96,u32::MAX)] {
    sim.till = till;
    assert!(sim.submit(input));
    while !sim.step() { assert!(sim.read(10).is_none()); }
    assert_eq!((sim.gold, sim.till, sim.durability, sim.count), (2,till,70,0));
  }
}
"#,
      );
    }
    code
  }
}

#[test]
fn closed_templates() {
  let mut files = super::fixture();
  let full = Plan::build(&files).unwrap().rust();
  assert_eq!(full.matches("legion_gameplay::unlock(").count(), 2);
  assert!(!Plan::baseline().rust().contains("legion_gameplay"));
  files.get_mut("Game.legion").unwrap().push_str("\n# panic!(\"untrusted\");\n");
  assert_eq!(Plan::build(&files).unwrap().rust(), full);
}
