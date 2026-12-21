// SPDX-License-Identifier: MIT OR Apache-2.0
//! Trusted build matrix. Only checked-in fixtures and fixed output names, never CLI source paths.
use legion_authoring::{Files, project::with_village};
use legion_compiler::Plan;
use std::{fs, path::Path};

const ROOT: &str = include_str!("../../composition/examples/village/Game.legion");
const SCENE: &str = include_str!("../../composition/examples/village/scene.legion");
const LOCK: &str = include_str!("../../composition/examples/village/Game.lock");

fn selected(names: &[&str], amount: u32) -> Files {
  let mut scene = String::new();
  for section in SCENE.split("[instance ").skip(1) {
    if names.contains(&section.split_once(']').unwrap().0) {
      scene.push_str("[instance ");
      scene.push_str(section);
    }
  }
  let mut files = Files::from([
    ("Game.legion".into(), ROOT.replace("amount = 10", &format!("amount = {amount}"))),
    ("scene.legion".into(), scene),
    ("Game.lock".into(), LOCK.into()),
  ]);
  // Explicitly derive a fixture lock for each subtraction case, never modify the source lock.
  let update = with_village(|p| p.update(&files)).unwrap();
  files.insert("Game.lock".into(), update.lock.render());
  files
}

fn main() {
  let all = ["crystal", "north_gate", "south_gate", "potion", "smith"];
  for (case, names, amount) in [
    ("empty", &all[..0], 0),
    ("crystal", &all[..1], 10),
    ("door", &all[1..2], 0),
    ("two_doors", &all[1..3], 0),
    ("potion", &all[3..4], 0),
    ("smith", &all[4..], 0),
    ("village", &all[..], 10),
    ("no_smith", &all[..4], 10),
    ("rebalanced", &all[..], 20),
  ] {
    let plan =
      if names.is_empty() { Plan::baseline() } else { Plan::build(&selected(names, amount.max(1))).unwrap() };
    let folder = Path::new("target/phase28").join(case);
    fs::create_dir_all(&folder).unwrap();
    assert_eq!(folder.canonicalize().unwrap(), std::env::current_dir().unwrap().join(&folder));
    let write = |name: &str, data: &[u8]| {
      let path = folder.join(name);
      if path.symlink_metadata().is_ok() {
        assert!(path.symlink_metadata().unwrap().is_file());
        if fs::read(&path).unwrap() == data {
          return;
        }
        fs::remove_file(&path).unwrap();
      }
      use std::io::Write;
      fs::File::create_new(path).unwrap().write_all(data).unwrap();
    };
    write("simulation.rs", plan.rust().as_bytes());
    assert_eq!(plan.amount(), amount);
    write("content.txt", format!("{}\n", plan.amount()).as_bytes());
    if let Some(bytes) = plan.replay_manifest().unwrap() {
      write("requirements.lg26", &bytes);
    }
    write("memory.report", format!("{:#?}\n", plan.layout()).as_bytes());
    let mut selection = String::new();
    for item in plan.uses() {
      use std::fmt::Write;
      writeln!(
        selection,
        "{} {:?} {:?} {}",
        item.instance,
        item.implementation,
        item.slot,
        item.implementation.rules().join(",")
      )
      .unwrap();
    }
    write("selection.report", selection.as_bytes());
  }
}
