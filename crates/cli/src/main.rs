// SPDX-License-Identifier: MIT OR Apache-2.0
//! Local Unix adapter. Only a trusted terminal, never transport input, can approve.
mod transaction;
use legion_authoring::{
  Diagnostic, Files, Result, decisions::Intent, policy::Policy, project::with_village, proposal::Edit,
};
use std::{
  io::{BufRead, IsTerminal, Write},
  path::Path,
};

fn snapshot(root: &Path) -> Result<Files> {
  let mut files = Files::new();
  for name in ["Game.legion", "scene.legion", "Game.lock"] {
    files.insert(name.into(), transaction::read(root, name)?);
  }
  match std::fs::symlink_metadata(root.join("Decisions.lap")) {
    Ok(_) => {
      files.insert("Decisions.lap".into(), transaction::read(root, "Decisions.lap")?);
    }
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
    Err(_) => return Err("cannot inspect decisions".into()),
  }
  Ok(files)
}
fn confirm(root: &Path, review: &str) -> bool {
  let Ok(mut tty) = std::fs::OpenOptions::new().read(true).write(true).open("/dev/tty") else {
    return false;
  };
  if !tty.is_terminal()
    || writeln!(tty, "Project: {root:?}\n{review}\nType APPLY to confirm this exact operation:").is_err()
  {
    return false;
  }
  let mut answer = String::new();
  std::io::BufReader::new(tty).read_line(&mut answer).is_ok() && answer == "APPLY\n"
}
fn apply(root: &Path, intent: Intent, edits: Vec<Edit>) -> Result<()> {
  let files = snapshot(root)?;
  with_village(|profile| {
    let proposal = profile.propose(&files, intent, edits)?;
    proposal.integrate(
      profile,
      &files,
      Policy::Local,
      |class, p| {
        let review = format!(
          "{class:?} {:?}\n{:#?}\nAffected: {:?}\nPlans: {:?}",
          p.intent(),
          p.changes(),
          p.consumers(),
          p.after().plans
        );
        confirm(root, &review)
      },
      |old, new| {
        transaction::apply(root, old, new).map_err(|m| Diagnostic::new("transaction.failed", m, "project"))
      },
    )
  })
}
fn run() -> Result<()> {
  let args: Vec<_> = std::env::args().skip(1).collect();
  let [command, dir] = args.as_slice() else {
    return Err("usage: legion recover|update-lock ROOT".into());
  };
  let root = Path::new(dir);
  match command.as_str() {
    "recover" if confirm(root, "Recover the pending local project transaction") => {
      Ok(transaction::recover(root)?)
    }
    "update-lock" => apply(
      root,
      Intent { requirements: vec!["Update approved local pins".into()], ..Default::default() },
      vec![Edit::UpdateLock],
    ),
    _ => Err("unknown or unapproved operation".into()),
  }
}
fn main() {
  if let Err(d) = run() {
    eprintln!("{}: {:?} {:?}", d.code, d.message, d.subject);
    std::process::exit(1);
  }
}
