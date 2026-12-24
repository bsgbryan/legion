// SPDX-License-Identifier: MIT OR Apache-2.0
//! Test-only river checkpoint transport. The independent voyage vectors live in river.ts.
#![cfg_attr(target_arch = "wasm32", no_std)]

include!(env!("RIVER_SOURCE"));
const SIZE: usize = if cfg!(regular) {
  136
} else if cfg!(curious) {
  104
} else {
  80
};

#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
  core::arch::wasm32::unreachable()
}

#[cfg(not(omitted))]
mod selected {
  use super::{Captain, SIZE};
  use core::task::Poll;
  #[cfg(curious)]
  use legion_gameplay::river::curiosity::Account;
  #[cfg(all(curious, not(regular), not(target_arch = "wasm32")))]
  use legion_gameplay::river::curiosity::OfferError;
  use legion_gameplay::{geography::Conditions, identity::WorldId, river::Frame};

  // Case 0: lit Willow, then cloud and changed current. Case 1 delays dusk.
  // Case 2 keeps the sky cloudy, all lights off and the current unchanged.
  fn frame(case: u8, tick: u8) -> Frame {
    // Begin with exactly the same missed Reach visit. Change only the account,
    // opportunity to hear it, or evidence available on subsequent visits.
    if case >= 9 {
      let mut f = frame(6, tick);
      if tick == 6 {
        f.exchange_accepted = true;
        f.speaking = case != 10;
      }
      if tick > 6 {
        f.clear = case != 12 || tick > 12;
        f.water.lit = if case == 9 || tick > 12 { 1 << 2 } else { 0 };
      }
      return f;
    }
    let elapsed = tick.saturating_sub(if case == 1 { 3 } else { 0 });
    let clear = case != 2 && elapsed <= 6;
    // Hold the first Reach visit fixed; vary visibility or the overlap with speech.
    let teaching = elapsed <= 6 && matches!(case, 3 | 4 | 6..=8);
    Frame {
      water: Conditions {
        safe: true,
        visible: case != 4 || !teaching,
        lit: if teaching {
          1 << 2
        } else if clear {
          1 << 1
        } else {
          0
        },
        changed: case < 2 && elapsed > 6,
      },
      closed: if teaching { 1 << 1 } else { 0 },
      exchange_accepted: matches!(case, 6 | 7) && teaching,
      speaking: match case {
        6 | 8 => (4..=5).contains(&elapsed),
        7 => elapsed == 4,
        _ => false,
      },
      emergency: case == 5 && elapsed == 2,
      informed: case == 5,
      evening: elapsed % 6 != 0,
      rested: true,
      clear,
      ..Frame::default()
    }
  }

  #[cfg(regular)]
  use legion_gameplay::identity::{Epoch, Object, Objects};
  #[cfg(regular)]
  struct Roster {
    ids: Objects<2>,
    person: Object,
    other: Object,
  }
  #[cfg(regular)]
  fn roster() -> Roster {
    // Fixed initial history in every independent probe. No later issuance.
    let mut ids = Objects::new(WorldId::MIN, Epoch::MIN);
    let person = ids.create().unwrap().0;
    let other = ids.create().unwrap().0;
    Roster { ids, person, other }
  }
  #[cfg(regular)]
  fn morning(c: &mut Captain, case: u8, tick: u8, n: u64, roster: &Roster) {
    use legion_gameplay::river::dock::Service::*;
    let mut f = Frame::default();
    f.water.visible = !(case == 17 && tick == 8);
    f.speaking = matches!(case, 15 | 16) && tick == 8;
    f.exchange_accepted = f.speaking;
    let watch = !(case == 18 && (7..=9).contains(&tick) || case == 22 && tick == 7);
    let arrival = match tick {
      2 | 5 | 11 => Some(roster.person),
      8 if matches!(case, 16 | 17) => Some(roster.person),
      8 if case == 19 => Some(roster.other),
      9 if case == 20 => Some(roster.person),
      7 if matches!(case, 21 | 22) => Some(roster.person),
      _ => None,
    };
    let service = match tick % 3 {
      1 => Start,
      2 => During,
      _ if tick == 9 && case == 21 => Cancel,
      _ => End,
    };
    c.sample(n, f, service, watch, arrival, &roster.ids).unwrap();
  }
  fn submit(c: &mut Captain, case: u8, tick: u8, #[cfg(regular)] ids: &Roster) {
    #[cfg(regular)]
    if case >= 14 {
      morning(c, case, tick, tick.into(), ids);
      return;
    }
    let f = frame(case, tick);
    #[cfg(curious)]
    if case >= 9 && tick == 5 {
      let account = Account { speaker: 7, place: if case == 11 { 3 } else { 2 }, observed: 5 };
      c.offer(tick.into(), f, account, 6).unwrap();
      return;
    }
    c.submit(tick.into(), f).unwrap();
  }

  fn finish(captain: &mut Captain, tick: u64, budget: u8) {
    for turn in 0..64 {
      let allowance = if budget == 0 { 1 + turn % 4 } else { u32::from(budget) };
      if let Poll::Ready(done) = captain.resume(allowance).unwrap() {
        assert_eq!(done, tick);
        return;
      }
    }
    panic!("river tick exceeded 64 resumes")
  }

  pub(super) fn run([case, budget, end, start]: [u8; 4], src: &[u8]) -> [u8; SIZE + 8] {
    assert!(
      case
        <= if cfg!(regular) {
          22
        } else if cfg!(curious) {
          13
        } else {
          8
        }
        && start <= end
        && end <= 24
    );
    #[cfg(regular)]
    let ids = roster();
    let mut captain = Captain::new(WorldId::MIN);
    if start != 0 {
      captain.restore(src).unwrap();
      assert_eq!(captain.save().unwrap().as_slice(), src);
    }
    for tick in start + 1..=end {
      submit(
        &mut captain,
        case,
        tick,
        #[cfg(regular)]
        &ids,
      );
      finish(&mut captain, tick.into(), budget);
      if budget == 1 {
        assert_eq!(captain.view().unwrap().tick, u64::from(tick));
      }
    }
    let mut out = [0; SIZE + 8];
    out[..SIZE].copy_from_slice(&captain.save().unwrap());
    let events = captain.events().unwrap();
    assert!(events.len() <= 7);
    out[SIZE] = events.len() as u8;
    out[SIZE + 1..SIZE + 1 + events.len()].copy_from_slice(events);
    out
  }

  #[cfg(not(target_arch = "wasm32"))]
  pub(super) fn bench() {
    use std::{hint::black_box, mem::size_of, time::Instant};
    let bytes = size_of::<Captain>();
    assert!(bytes <= 1024, "river owner exceeds 1 KiB");
    let mut samples = [0u128; 5];
    // Exercise active voyages rather than spending most of the run idle at home.
    for batch in 0..=samples.len() {
      let count = if batch == 0 { 100 } else { 6000 };
      let start = Instant::now();
      for _ in 0..count {
        #[cfg(regular)]
        let ids = roster();
        let mut captain = Captain::new(WorldId::MIN);
        for tick in 1..=18 {
          submit(
            &mut captain,
            black_box(if cfg!(regular) {
              14
            } else if cfg!(curious) {
              12
            } else {
              0
            }),
            tick,
            #[cfg(regular)]
            &ids,
          );
          finish(&mut captain, tick.into(), 4);
          black_box(captain.events().unwrap());
        }
        black_box(&captain);
      }
      if batch != 0 {
        samples[batch - 1] = start.elapsed().as_nanos();
      }
    }
    samples.sort();
    eprintln!("owner {bytes} bytes; 108k ticks + 6000 starts, median {} ns", samples[2]);
    assert!(samples[2] < 100_000_000, "108k ticks exceeded 100 ms");

    #[cfg(regular)]
    let ids = roster();
    let mut captain = Captain::new(WorldId::MIN);
    for cycle in 0..10_000 {
      for tick in 1..=18 {
        let n = cycle * 18 + u64::from(tick);
        let mut sample = frame(0, tick);
        sample.exchange_accepted = true;
        sample.speaking = cycle % 2 == 0;
        #[cfg(regular)]
        morning(&mut captain, 14, tick, n, &ids);
        #[cfg(all(curious, not(regular)))]
        if tick == 1 {
          let a = Account { speaker: 9, place: 2, observed: n };
          captain.offer(n, sample, a, n + 1).unwrap();
        } else {
          if tick == 2 {
            let a = Account { speaker: 9, place: 3, observed: n };
            assert_eq!(captain.offer(n, sample, a, n + 1), Err(OfferError::Occupied));
            sample.speaking = false;
          }
          captain.submit(n, sample).unwrap();
        }
        #[cfg(not(curious))]
        captain.submit(n, sample).unwrap();
        assert!(captain.submit(n, frame(0, tick)).is_err());
        finish(&mut captain, n, 1);
        if sample.speaking {
          assert!(!captain.events().unwrap().contains(&5));
        }
      }
      #[cfg(regular)]
      assert_eq!(
        captain.evidence().unwrap(),
        (Some(legion_gameplay::river::dock::Outcome::Absent), 0, 9)
      );
      let save = captain.save().unwrap();
      assert_eq!(u64::from_le_bytes(save[21..29].try_into().unwrap()), (cycle + 1) * 18);
      assert!(captain.restore(&save[..SIZE - 1]).is_err());
      assert_eq!(captain.save().unwrap(), save);
      captain.restore(&save).unwrap();
    }
  }
}

#[cfg(not(omitted))]
use selected::run;

#[cfg(omitted)]
fn run(_: [u8; 4], _: &[u8]) -> [u8; SIZE + 8] {
  [0; SIZE + 8]
}

/// Return one little-endian word of the save and length-prefixed event trace.
/// Header bytes: weather case, work allowance (0 = mixed), end tick, saved tick.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn river(
  header: u32,
  index: u32,
  a: u64,
  b: u64,
  c: u64,
  d: u64,
  e: u64,
  f: u64,
  g: u64,
  h: u64,
  i: u64,
  j: u64,
  #[cfg(curious)] k: u64,
  #[cfg(curious)] l: u64,
  #[cfg(curious)] m: u64,
  #[cfg(regular)] n: u64,
  #[cfg(regular)] o: u64,
  #[cfg(regular)] p: u64,
  #[cfg(regular)] q: u64,
) -> u64 {
  let mut src = [0; SIZE];
  #[cfg(regular)]
  let words = [a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q];
  #[cfg(all(curious, not(regular)))]
  let words = [a, b, c, d, e, f, g, h, i, j, k, l, m];
  #[cfg(not(curious))]
  let words = [a, b, c, d, e, f, g, h, i, j];
  for (part, word) in src.chunks_exact_mut(8).zip(words) {
    part.copy_from_slice(&word.to_le_bytes());
  }
  let out = run(header.to_le_bytes(), &src);
  let offset = index as usize * 8;
  u64::from_le_bytes(out[offset..offset + 8].try_into().unwrap())
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
  use std::io::{Read, Write};
  #[cfg(not(omitted))]
  if std::env::args().nth(1).as_deref() == Some("bench") {
    selected::bench();
    return;
  }
  let mut input = Vec::new();
  std::io::stdin().take((SIZE as u64 + 4) * 2048 + 1).read_to_end(&mut input).unwrap();
  assert_eq!(input.len() % (SIZE + 4), 0);
  let mut out = std::io::stdout().lock();
  for record in input.chunks_exact(SIZE + 4) {
    out.write_all(&run(record[..4].try_into().unwrap(), &record[4..])).unwrap();
  }
}
