// SPDX-License-Identifier: MIT OR Apache-2.0
//! What changes when the river does? A trusted observer, not a resident camera.
use legion_gameplay::{
  geography::Conditions,
  identity::WorldId,
  river::{Frame, River},
};

fn main() {
  let mut world = River::<true>::new(WorldId::MIN);
  let mut tick = 0;
  for (weather, rested, clear, changed) in [
    ("A long day", false, true, false),
    ("Clear sky", true, true, false),
    ("Cloud cover, new current", true, false, true),
    ("Still cloudy, same current", true, false, true),
  ] {
    println!("\n{weather}");
    let mut sailed = false;
    for evening in [true, true, true, true, true, false] {
      tick += 1;
      let water = Conditions { safe: true, visible: true, lit: if clear { 2 } else { 0 }, changed };
      world.submit(tick, Frame { evening, rested, clear, water, ..Frame::default() }).unwrap();
      while world.resume(1).unwrap().is_pending() {}
      let place = world.view().unwrap().position;
      for event in world.events().unwrap() {
        match event {
          1 => println!("  She makes a plan. The ferry is still tied up."),
          2 => {
            sailed = true;
            println!("  She takes the ferry to release spot {place}.");
          }
          3 => println!("  The engine goes quiet."),
          4 => println!(
            "  The current carries her to {}.",
            ["Dock", "Willow Bend", "Western Reach", "Reed Beds"][usize::from(place)]
          ),
          5 => println!(
            "  She notices the light: {}.",
            if world.save().unwrap()[60] & 1 != 0 { "golden" } else { "muted" }
          ),
          6 => println!("  Back at the dock."),
          _ => unreachable!("no interruptions in this experiment"),
        }
      }
    }
    if !sailed {
      println!("  The boat stays at the dock.");
    }
  }
}
