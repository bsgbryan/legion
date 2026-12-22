// SPDX-License-Identifier: MIT OR Apache-2.0
//! Test-only bounded cross-restore probe. No production ABI or host imports.
#![cfg_attr(target_arch = "wasm32", no_std)]
use legion_gameplay::{
  capacity::Counts,
  ferry::Ferry,
  identity::{Epochs, WorldId},
  participation::{Mode, Principal, Request, Right},
};

#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
  core::arch::wasm32::unreachable()
}

const OWNER: Principal = Principal::MIN;
const VIEW: bool = cfg!(viewer);
const CONTROL: bool = cfg!(controller);
const MODE: Mode = if CONTROL { Mode::Participatory } else { Mode::Sealed };
fn launch<const R: bool>(epochs: &mut Epochs) -> Ferry<R> {
  Ferry::new(WorldId::MIN, epochs, MODE, Counts::required(R, MODE)).unwrap()
}

fn trace<const R: bool>(case: u8, budget: u8, end: u8, src: &[u8]) -> [u8; 72] {
  assert!(end <= 14);
  let mut epochs = Epochs::default();
  let mut f = launch::<R>(&mut epochs);
  if !src.is_empty() {
    f.restore(src, 1, &mut epochs).unwrap();
  }
  let from = f.tick().unwrap();
  assert!(from <= u64::from(end));
  let research = f.grant(OWNER, Right::Research, 0, 15).unwrap();
  let dock = VIEW.then(|| f.grant(OWNER, Right::Dock, 0, 15).unwrap());
  let mut turn = 0;
  for tick in from + 1..=u64::from(end) {
    let override_action = match tick {
      11 if CONTROL && case & 2 != 0 => Some((Right::Repair, 1)),
      13 if CONTROL && case & 4 != 0 => Some((Right::Control, 2)),
      _ => None,
    };
    if let Some((right, code)) = override_action {
      let grant = f.grant(OWNER, right, tick, tick + 1).unwrap();
      let cmd = Request { caller: OWNER, grant, code };
      assert_eq!(f.submit(tick, &[cmd]).unwrap().unwrap() as u8, code);
    } else {
      f.empty(tick).unwrap();
    }
    loop {
      let work = if budget == 0 { [1, 2, 3, 4][turn % 4] } else { u32::from(budget) };
      turn += 1;
      if f.resume(work).unwrap().is_ready() {
        break;
      }
    }
    if let Some(token) = dock {
      core::hint::black_box(f.observe(OWNER, token, Right::Dock).unwrap());
    }
  }
  let mut out = [0; 72];
  f.save(&mut out).unwrap();
  let (_, events) = f.research(OWNER, research).unwrap();
  out[64] = events.ordered().len() as u8;
  for (slot, event) in out[65..].iter_mut().zip(events.ordered()) {
    *slot = *event as u8;
  }
  out
}
fn run(header: [u8; 4], src: &[u8]) -> [u8; 72] {
  let [case, budget, end, restore] = header;
  let input = if restore != 0 { src } else { &[] };
  if cfg!(reporting) && case & 1 != 0 {
    trace::<true>(case, budget, end, input)
  } else {
    trace::<false>(case, budget, end, input)
  }
}

/// Return one of nine words, accepting eight words of checkpoint by value.
/// Header bytes: case, work budget (0=mixed), end tick, restore flag.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn ferry(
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
) -> u64 {
  let mut input = [0; 64];
  for (part, word) in input.chunks_exact_mut(8).zip([a, b, c, d, e, f, g, h]) {
    part.copy_from_slice(&word.to_le_bytes());
  }
  let out = run(header.to_le_bytes(), &input);
  let start = index as usize * 8;
  u64::from_le_bytes(out[start..start + 8].try_into().unwrap())
}

#[cfg(not(target_arch = "wasm32"))]
fn bench() {
  use legion_gameplay::checkpoint::Snapshot;
  use std::{hint::black_box, mem::size_of, time::Instant};
  let mut epochs = Epochs::default();
  let mut f = launch::<true>(&mut epochs);
  let mut save = [0; 64];
  f.empty_prefix([(); 9]).unwrap();
  for t in 10..=11 {
    f.empty(t).unwrap();
    assert!(f.resume(4).unwrap().is_ready());
  }
  f.save(&mut save).unwrap();
  let token = f.grant(OWNER, Right::Dock, 0, u64::MAX).unwrap();
  let measure = |label: &str, op: &mut dyn FnMut()| {
    for _ in 0..1000 {
      op();
    }
    let mut samples = [0u128; 5];
    for sample in &mut samples {
      let start = Instant::now();
      for _ in 0..100_000 {
        op();
      }
      *sample = start.elapsed().as_nanos();
    }
    samples.sort();
    assert!(samples[2] < 100_000_000, "100k {label} exceeded 100 ms");
    eprintln!("{label}: 100k median {} ns", samples[2]);
  };
  assert!(size_of::<Ferry<true>>() <= 1024 && size_of::<Snapshot<true>>() <= 128);
  eprintln!(
    "owner {} bytes, staging {} bytes, {:?}",
    size_of::<Ferry<true>>(),
    size_of::<Snapshot<true>>(),
    f.usage()
  );
  measure("step", &mut || {
    f.empty(f.tick().unwrap() + 1).unwrap();
    assert!(f.resume(4).unwrap().is_ready());
    black_box(&f);
  });
  measure("observe", &mut || {
    black_box(black_box(&f).observe(OWNER, token, Right::Dock).unwrap());
  });
  measure("restore", &mut || {
    f.restore(black_box(&save), 1, &mut epochs).unwrap();
    black_box(&f);
  });
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
  use std::io::{Read, Write};
  if cfg!(benchmark) {
    bench();
    return;
  }
  let mut input = Vec::new();
  std::io::stdin().take(68 * 2048 + 1).read_to_end(&mut input).unwrap();
  assert_eq!(input.len() % 68, 0);
  let mut out = std::io::stdout().lock();
  for record in input.chunks_exact(68) {
    out.write_all(&run(record[..4].try_into().unwrap(), &record[4..])).unwrap();
  }
}
