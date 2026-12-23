// SPDX-License-Identifier: MIT OR Apache-2.0
//! Something Worth Seeing. AI-assisted Legion example under Bryan Maynard's direction.
//! The narrator reads trusted diagnostics, not a view available to an inhabitant.
use legion_gameplay::{
  geography::{Conditions, REACH, WILLOW},
  identity::WorldId,
  river::{
    Frame,
    curiosity::{Account, Curious},
  },
};
use std::fmt::Write;

fn evenings(audible: bool, clear: bool, golden: bool) -> String {
  let mut world = Curious::<true>::new(WorldId::MIN);
  let mut log = String::new();
  let mut tick = 0;
  let places = ["dock", "Willow Bend", "Western Reach", "Reed Beds"];
  for (first, sky, light) in [(true, true, true), (false, clear, golden), (false, true, true)] {
    for evening in [true, true, true, true, true, false] {
      tick += 1;
      let frame = Frame {
        water: Conditions {
          safe: true,
          visible: true,
          lit: if light { 1 << REACH } else { 0 },
          changed: false,
        },
        evening,
        rested: true,
        clear: sky,
        closed: if first { 1 << WILLOW } else { 0 },
        exchange_accepted: first,
        speaking: first && (evening || audible),
        ..Frame::default()
      };
      // The companion speaks about the landing after the captain misses the light.
      let at_reach = world.view().unwrap().position == REACH;
      if first && at_reach {
        world
          .offer(tick, frame, Account { speaker: 7, place: REACH, observed: tick }, tick + 1)
          .unwrap();
      } else {
        world.submit(tick, frame).unwrap();
      }
      while world.resume(1).unwrap().is_pending() {}
      let saved = world.save().unwrap();
      let events = world.events().unwrap();
      let attachment = saved[35 + usize::from(REACH)];
      if saved[80] == 2 {
        writeln!(
          log,
          "  Heard a report of light at {}. Reach attachment: {attachment}.",
          places[usize::from(saved[82])]
        )
        .unwrap();
      }
      if events.contains(&1) {
        writeln!(log, "  Plans a trip to {}.", places[usize::from(saved[30])]).unwrap();
      }
      if events.contains(&6) {
        let observation = if !events.contains(&5) {
          "no observation"
        } else if saved[60] & 1 != 0 {
          "golden light"
        } else if saved[60] & 2 != 0 {
          "dark under clear skies"
        } else {
          "cloudy and inconclusive"
        };
        let open = if saved[80] == 3 { " Question still open." } else { "" };
        writeln!(log, "  Home: {observation}. Reach attachment: {attachment}.{open}").unwrap();
      }
    }
    if !first && clear {
      break;
    }
  }
  log
}

fn main() {
  for (title, audible, clear, lit) in [
    ("The report goes unheard", false, true, true),
    ("She hears it, but finds darkness", true, true, false),
    ("She hears it and sees the light herself", true, true, true),
    ("Clouds first, then another evening", true, false, false),
  ] {
    println!("{title}\n{}", evenings(audible, clear, lit));
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn the_story_is_not_the_experience() {
    let silent = evenings(false, true, true);
    assert!(!silent.contains("Heard"));
    assert!(silent.contains("Plans a trip to Willow Bend."));
    let dark = evenings(true, true, false);
    assert!(dark.contains("Heard a report of light at Western Reach. Reach attachment: 0."));
    assert!(dark.ends_with("dark under clear skies. Reach attachment: 0.\n"));
    let cloudy = evenings(true, false, false);
    assert!(cloudy.contains("Question still open."));
    assert_eq!(cloudy.matches("Plans a trip to Western Reach.").count(), 3);
    for log in [cloudy, evenings(true, true, true)] {
      assert_eq!(log.matches("Heard").count(), 1);
      assert!(log.ends_with("golden light. Reach attachment: 2.\n"));
    }
  }
}
