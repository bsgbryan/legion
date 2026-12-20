// SPDX-License-Identifier: MIT OR Apache-2.0
//! Test-only replay, compiled from the same source natively and as a Wasm module.
#![cfg_attr(target_arch = "wasm32", no_std)]

use legion::{Component, Runner, Store, World};
use core::task::Poll;

#[derive(Default, Clone, Copy)]
struct Counter(u32);
impl Component for Counter { const ID: usize = 0; }

#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { core::arch::wasm32::unreachable() }

/// Return one logical value after a bounded replay. The test module has one
/// export with this name and accepts no pointers from its caller.
#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn replay(ticks: u32, index: u32) -> u32 {
  if ticks > 64 || index >= 17 { return u32::MAX; }
  let mut store = Store::<Counter>::default();
  let mut world = World::new().unwrap();
  world.register(&mut store).unwrap();
  let entities: [_; 17] = core::array::from_fn(|i| {
    let e = world.spawn().unwrap();
    world.insert(e, Counter(i as u32)).unwrap();
    e
  });
  world.add_system(world.query::<Counter>().unwrap(), |row, _| {
    let x = &mut row.get_mut::<Counter>()?.0;
    *x = x.wrapping_mul(3).wrapping_add(1);
    Ok(())
  }).unwrap();
  let mut runner = Runner::new(world);
  for _ in 0..ticks {
    assert_eq!(runner.step_tick(), Poll::Pending);
    assert!(runner.completed().is_none());
    assert_eq!(runner.step_tick(), Poll::Pending);
    assert_eq!(runner.step_tick(), Poll::Ready(Ok(())));
  }
  runner.completed().unwrap().get::<Counter>(entities[index as usize]).unwrap().0
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
  for tick in 0..=64 {
    for index in 0..17 { println!("{}", replay(tick, index)); }
  }
}
