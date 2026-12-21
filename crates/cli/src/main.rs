// SPDX-License-Identifier: MIT OR Apache-2.0
//! Local Unix adapter. Only a trusted terminal, never transport input, can approve.
mod json;
mod local;
mod mcp;
use local::TOOLS;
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
fn run(args: &[String], structured: bool) -> Result<()> {
  let [cmd, dir, params @ ..] = args else {
    return Err("usage: legion [--json] OP ROOT [key=value ...]".into());
  };
  let root = Path::new(dir);
  if cmd == "mcp" {
    if structured || !params.is_empty() {
      return Err("usage: legion mcp ROOT".into());
    }
    let mut session = local::Session::default();
    return mcp::serve(|op, args| {
      session.dispatch(root, op, &args).map(|rows| local::render(&rows)).map_err(|d| local::failure(&d))
    })
    .map_err(|_| Diagnostic::new("transport.io", "stdio failure", "mcp"));
  }
  let mut fields = legion_authoring::Row::new();
  for arg in params {
    let (key, value) = arg.split_once('=').ok_or("expected key=value")?;
    if fields.insert(key.into(), value.into()).is_some() {
      return Err("duplicate argument".into());
    }
  }
  let rows = match cmd.as_str() {
    "recover" if fields.is_empty() => {
      if !confirm(root, "Recover pending local project transaction") {
        return Err("recovery denied".into());
      }
      transaction::recover(root)?;
      vec![]
    }
    "change.apply" => {
      let (intent, edits) = local::edits(&fields)?;
      apply(root, intent, edits)?;
      vec![]
    }
    op => local::Session::default().dispatch(root, op, &fields)?,
  };
  let output = local::render(&rows);
  if output.len() > legion_authoring::RESPONSE_LIMIT {
    return Err("response limit".into());
  }
  if structured {
    println!("{output}");
  } else {
    for row in rows {
      for (k, v) in row {
        println!("{k}: {v:?}");
      }
      println!();
    }
  }
  Ok(())
}
fn main() {
  let mut args: Vec<_> = std::env::args().skip(1).collect();
  let structured = args.first().is_some_and(|s| s == "--json");
  if structured {
    args.remove(0);
  }
  if let Err(d) = run(&args, structured) {
    if structured {
      println!("{}", local::failure(&d));
    } else {
      eprintln!("{}: {:?} {:?}", d.code, d.message, d.subject);
    }
    std::process::exit(1);
  }
}
