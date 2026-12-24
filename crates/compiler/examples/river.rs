// SPDX-License-Identifier: MIT OR Apache-2.0
//! AI-assisted Legion river build fixture requested by Bryan Maynard.
//! Redirect stdout into the probe's include file; diagnostics use stderr only.

use std::{
  env,
  io::{self, Write},
  process::ExitCode,
};

fn main() -> ExitCode {
  let mut args = env::args_os().skip(1);
  let profile = args.next();
  let Some(name) =
    profile.as_deref().and_then(|arg| arg.to_str()).filter(|_| args.next().is_none())
  else {
    eprintln!("usage: river <full|no_attachment|curious|explorer|regular|omitted>");
    return ExitCode::FAILURE;
  };
  match legion_compiler::river::emit(name) {
    Ok(source) => {
      let mut out = io::stdout().lock();
      if let Err(error) = out.write_all(source.as_bytes()).and_then(|()| out.flush()) {
        eprintln!("river: cannot write generated source: {error}");
        return ExitCode::FAILURE;
      }
      ExitCode::SUCCESS
    }
    Err(error) => {
      eprintln!("{}: {}: {:?}", error.path, error.reason, error.subject);
      ExitCode::FAILURE
    }
  }
}
