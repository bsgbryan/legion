// SPDX-License-Identifier: MIT OR Apache-2.0
//! In-memory LAP review and publication probe, not a production ABI.
#![deny(warnings, missing_docs)]

use legion_authoring::{
  Diagnostic, Files,
  composition::{catalog::Target, game::Scalar, identity::Id},
  decisions::Intent,
  policy::{Class, Policy},
  project::{Inspection, Profile, with_village},
  proposal::{Edit, Proposal},
};

fn village() -> Files {
  Files::from([
    (
      "Game.legion".into(),
      include_str!("../crates/composition/examples/village/Game.legion").into(),
    ),
    (
      "scene.legion".into(),
      include_str!("../crates/composition/examples/village/scene.legion").into(),
    ),
    ("Game.lock".into(), include_str!("../crates/composition/examples/village/Game.lock").into()),
  ])
}

fn inspect(view: &Inspection, crystal: Id) -> [u32; 6] {
  let game = &view.game;
  let instance = game.occurrences.iter().find(|o| o.id == crystal).unwrap();
  let Scalar::Number(amount) = instance.values["amount"] else { panic!("expected numeric amount") };
  let [native, wasm] = &view.plans;
  assert_eq!((native.target, wasm.target), (Target::Native, Target::Wasm));
  [
    amount.try_into().unwrap(),
    game.occurrences.len().try_into().unwrap(),
    game.cost.bytes.try_into().unwrap(),
    game.cost.work.try_into().unwrap(),
    native.code_bytes.try_into().unwrap(),
    wasm.code_bytes.try_into().unwrap(),
  ]
}

fn reject(
  profile: &Profile<'_>,
  proposal: &Proposal,
  current: &Files,
  policy: Policy,
  expected: Diagnostic,
) -> u32 {
  let mut reviewed = false;
  let result = proposal.integrate(
    profile,
    current,
    policy,
    |class, exact| {
      assert_eq!(class, Class::Configuration);
      assert!(exact == proposal);
      reviewed = true;
      false
    },
    |_, _| panic!("published a rejected edit"),
  );
  assert_eq!(result, Err(expected));
  u32::from(reviewed)
}

fn observations() -> Vec<u32> {
  with_village(|profile| {
    let files = village();
    let edit = Edit::Set(
      "Game.legion".into(),
      "variant red_crystal".into(),
      "value.amount".into(),
      Scalar::Number(20),
    );
    let mut intent = Intent {
      requirements: vec!["Raise maximum health by 20 without healing".into()],
      ..Default::default()
    };
    let p = profile.propose(&files, intent.clone(), vec![edit.clone()]).unwrap();
    let crystal = Id::from_bytes(0x21_u128.to_be_bytes()).unwrap();
    let mut trace = inspect(p.before().unwrap(), crystal).to_vec();
    trace.extend(inspect(p.after(), crystal));
    let changes = p.changes();
    let [hunk] = changes.as_slice() else { panic!("expected one changed file") };
    let mut expected = village();
    let game = expected.get_mut("Game.legion").unwrap();
    *game = game.replacen("value.amount = 10", "value.amount = 20", 1);
    assert!(p.base() == &files && p.proposed() == &expected);
    trace.extend([
      hunk.line.try_into().unwrap(),
      u32::from(p.consumers().iter().copied().eq([crystal])),
      u32::from(p.proposed()["Game.lock"] == files["Game.lock"]),
      u32::from(p.class() == Class::Configuration),
    ]);

    let denied =
      Diagnostic::new("authority.denied", "independent host approval required", "proposal");
    trace.push(reject(profile, &p, &files, Policy::default(), denied.clone()));
    trace.push(reject(profile, &p, &files, Policy::Local, denied));
    intent.questions.push("Should existing saves change?".into());
    let pending = profile.propose(&files, intent, vec![edit]).unwrap();
    trace.push(reject(
      profile,
      &pending,
      &files,
      Policy::Local,
      Diagnostic::new("intent.unresolved", "unresolved questions", "proposal"),
    ));
    for name in ["Game.legion", "scene.legion", "Game.lock"] {
      let mut stale = files.clone();
      stale.get_mut(name).unwrap().push('\n');
      trace.push(reject(
        profile,
        &p,
        &stale,
        Policy::Local,
        Diagnostic::new("conflict.stale", "project or validation changed", "proposal"),
      ));
    }

    let mut published = false;
    p.integrate(
      profile,
      &files,
      Policy::Local,
      |class, exact| class == Class::Configuration && exact == &p,
      |base, next| {
        assert!(base == &files && next == &expected);
        published = true;
        Ok(())
      },
    )
    .unwrap();
    assert!(published && files == village());
    trace.push(u32::from(published));
    for text in [&hunk.file, &hunk.removed, &hunk.added] {
      trace.extend(text.bytes().map(u32::from));
      trace.push(0);
    }
    for (effect, field, value) in [
      ("unanswered", "target", "native"),
      ("unanswered", "target", "wasm"),
      ("absence", "target", "gpu"),
      ("permanent", "budget", "1"),
      ("max-health", "alternative", "heal"),
    ] {
      let args = legion_authoring::Row::from([
        ("intent".into(), "Example".into()),
        ("effects".into(), effect.into()),
        (field.into(), value.into()),
      ]);
      let rows = legion_authoring::design::review(&args).unwrap();
      for text in [&rows[1]["status"], &rows.last().unwrap()["status"]] {
        trace.extend(text.bytes().map(u32::from));
        trace.push(0);
      }
    }
    trace
  })
}

/// Return one deterministic observation or the out-of-range sentinel.
// SAFETY: only this isolated test module exports this symbol.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn authoring(index: u32) -> u32 {
  observations().get(index as usize).copied().unwrap_or(u32::MAX)
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
  let reference = observations();
  let start = std::time::Instant::now();
  for _ in 0..128 {
    assert_eq!(observations(), reference);
  }
  let elapsed = start.elapsed();
  eprintln!("128 native village rejection/recovery cycles: {elapsed:?}");
  assert!(elapsed < std::time::Duration::from_secs(3), "authoring regression budget");
  for value in reference {
    println!("{value}");
  }
}
