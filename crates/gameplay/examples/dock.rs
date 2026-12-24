// SPDX-License-Identifier: MIT OR Apache-2.0
//! A trusted narrator for Bryan Maynard's headless river experiment.
//! Original AI-assisted demonstration; the camera cannot read this evidence.
use legion_gameplay::{
  identity::{Epoch, Object, Objects, WorldId},
  river::{
    Frame,
    dock::{Outcome, Regular, Service},
  },
};
use std::task::Poll;

type Captain = Regular<true>;
type Evidence = (Option<Outcome>, u8, u64);

fn morning(
  c: &mut Captain,
  roster: &Objects<1>,
  visitor: Option<Object>,
  listening: bool,
) -> Evidence {
  for service in [Service::Start, Service::During, Service::End] {
    let tick = c.view().unwrap().tick + 1;
    let middle = service == Service::During;
    let mut frame = Frame::default();
    frame.water.visible = true;
    frame.speaking = middle;
    frame.exchange_accepted = listening;
    c.sample(tick, frame, service, true, if middle { visitor } else { None }, roster).unwrap();
    assert_eq!(c.resume(4), Ok(Poll::Ready(tick)));
  }
  c.evidence().unwrap()
}

fn experiment() -> [Evidence; 4] {
  let mut roster = Objects::<1>::new(WorldId::MIN, Epoch::MIN);
  let person = roster.create().unwrap().0;
  let mut c = Captain::new(WorldId::MIN);
  for _ in 0..2 {
    morning(&mut c, &roster, Some(person), false);
  }
  let dawn = c.save().unwrap();
  let watched = morning(&mut c, &roster, None, false);
  let return_visit = morning(&mut c, &roster, Some(person), false);
  c.restore(&dawn).unwrap();
  let listening = morning(&mut c, &roster, None, true);
  let empty = c.save().unwrap();
  c.restore(&dawn).unwrap();
  let missed = morning(&mut c, &roster, Some(person), true);
  // Ground truth changed. Not one byte of the captain's evidence should change.
  assert_eq!(c.save().unwrap(), empty);
  [watched, listening, missed, return_visit]
}

fn main() {
  println!("After two familiar mornings, rewind the same dawn. What can Mira tell?");
  for (scene, (result, support, question)) in [
    "Empty, watching",
    "Empty, listening",
    "Arrival while listening",
    "Return after watched absence",
  ]
  .into_iter()
  .zip(experiment())
  {
    let open = if question == 0 { "none".to_owned() } else { format!("since tick {question}") };
    println!("{scene:30} {:?} | support {support}/3 | unanswered: {open}", result.unwrap());
  }
}

#[test]
fn seeing_someone_again_does_not_explain_yesterday() {
  use Outcome::*;
  assert_eq!(
    experiment(),
    [(Some(Absent), 1, 9), (Some(Unknown), 2, 0), (Some(Unknown), 2, 0), (Some(Observed), 2, 9)]
  );
}
