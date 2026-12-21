// SPDX-License-Identifier: MIT OR Apache-2.0
//! Offline village specialization. No plugin loading or execution of project text.
#![forbid(unsafe_code)]
use legion_authoring::{Files, Result, composition::{decode, game::Game}, project::with_village};

/// Rebuild from the trusted local snapshot and check both targets before lowering.
pub fn accepted(files: &Files, manifest: &[u8]) -> Result<Game> {
  with_village(|p| Ok(decode::checked(manifest, &p.inspect(files)?.game)?))
}

#[cfg(test)]
fn fixture() -> Files {
  Files::from([
    ("Game.legion".into(), include_str!("../../composition/examples/village/Game.legion").into()),
    ("scene.legion".into(), include_str!("../../composition/examples/village/scene.legion").into()),
    ("Game.lock".into(), include_str!("../../composition/examples/village/Game.lock").into()),
  ])
}
#[test]
fn accepted_bytes_are_not_authority() {
  use legion_authoring::composition::manifest;
  let mut files = fixture();
  let game = with_village(|p| p.inspect(&files).unwrap().game);
  let bytes = manifest::encode(&game).unwrap();
  assert_eq!(accepted(&files, &bytes).unwrap(), game);
  assert!(accepted(&files, &bytes[1..]).is_err());
  files.insert("Game.legion".into(), files["Game.legion"].replace("amount = 10", "amount = 20"));
  assert!(accepted(&files, &bytes).is_err());
}
