// SPDX-License-Identifier: MIT OR Apache-2.0
// Adapted from HOS src/ecs/runner.rs at f531ccc for standalone Legion.

use core::task::Poll;
use super::{Component, Entity, Error, Stats, World};

/// Maximum candidate rows or deferred operations per foreground turn.
pub const BATCH: usize = 8;
/// Maximum structural changes buffered across all systems in a tick.
pub const DEFERRED: usize = 16;

/// A single matching entity. No structural access is available while iterating.
pub struct Row<'r, 'w> {
  world: &'r mut World<'w>,
  entity: Entity,
}

impl Row<'_, '_> {
  /// Identity for later commands.
  pub fn entity(&self) -> Entity { self.entity }
  /// Read a required or optional component on this entity.
  pub fn get<T: Component>(&self) -> Result<&T, Error> { self.world.get(self.entity) }
  /// Mutate this entity only. Rust prevents overlapping mutable borrows.
  pub fn get_mut<T: Component>(&mut self) -> Result<&mut T, Error> { self.world.get_mut(self.entity) }
}

/// Restricted structural access to the target of one command.
pub struct Edit<'r, 'w>(Row<'r, 'w>);

impl Edit<'_, '_> {
  /// Attach or overwrite a component.
  pub fn insert<T: Component>(&mut self, value: T) -> Result<Option<T>, Error> {
    self.0.world.insert(self.0.entity, value)
  }
  /// Detach one component.
  pub fn remove<T: Component>(&mut self) -> Result<T, Error> { self.0.world.remove(self.0.entity) }
}

/// Runs once per match. Return an error to record it, not to roll back earlier work.
pub type System = fn(&mut Row<'_, '_>, &mut Commands) -> Result<(), Error>;
/// Short owner-core edit with one caller-supplied word of input.
pub type Change = fn(&mut Edit<'_, '_>, usize) -> Result<(), Error>;

/// A value-only change, safe to transfer from a worker without sharing the world.
#[derive(Clone, Copy)]
pub enum Command {
  /// Allocate and initialize. Failure removes the partially built entity.
  Spawn(Change, usize),
  /// Edit an existing entity. Successful edits before an error remain in effect.
  Update(Entity, Change, usize),
  /// Destroy an entity and every attached component.
  Despawn(Entity),
}

impl Command {
  fn apply(self, world: &mut World<'_>) -> Result<Entity, Error> {
    match self {
      Self::Spawn(init, input) => {
        let entity = world.spawn()?;
        if let Err(error) = init(&mut Edit(Row { world, entity }), input) {
          world.despawn(entity)?;
          return Err(error);
        }
        Ok(entity)
      }
      Self::Update(entity, change, input) => {
        world.validate(entity)?;
        change(&mut Edit(Row { world, entity }), input)?;
        Ok(entity)
      }
      Self::Despawn(entity) => { world.despawn(entity)?; Ok(entity) }
    }
  }
}

/// Tick-local FIFO. Commands are copied, never executed inside a query.
pub struct Commands {
  slots: [Option<Command>; DEFERRED],
  len: usize,
}

impl Commands {
  /// Queue a change or return `CommandsFull` without disturbing accepted changes.
  pub fn push(&mut self, command: Command) -> Result<(), Error> {
    let slot = self.slots.get_mut(self.len).ok_or(Error::CommandsFull)?;
    *slot = Some(command);
    self.len += 1;
    Ok(())
  }
}

struct Tick {
  system: usize,
  cursor: usize,
  changes: Commands,
  first: Option<Error>,
}

impl Tick {
  fn new() -> Self {
    Self { system: 0, cursor: 0, changes: Commands { slots: [None; DEFERRED], len: 0 }, first: None }
  }

  fn record(&mut self, stats: &mut Stats, result: Result<(), Error>) {
    if let Err(error) = result {
      stats.failures = stats.failures.saturating_add(1);
      self.first.get_or_insert(error);
    }
  }

  // No structural changes until the last query finishes. Dense indices and
  // driver lengths therefore remain stable across scheduler yields.
  fn step(&mut self, world: &mut World<'_>) -> bool {
    if self.system < world.count {
      let (query, run) = world.systems[self.system].unwrap();
      let driver = world.driver(query);
      let len = world.columns[driver].as_ref().unwrap().slots().len();
      let end = len.min(self.cursor + BATCH);
      for i in self.cursor..end {
        let slot = world.columns[driver].as_ref().unwrap().slots()[i];
        world.stats.candidates = world.stats.candidates.saturating_add(1);
        if world.masks[slot as usize] & query.mask != query.mask { continue; }
        world.stats.matches = world.stats.matches.saturating_add(1);
        let entity = world.entity(slot);
        let result = run(&mut Row { world, entity }, &mut self.changes);
        self.record(&mut world.stats, result);
      }
      self.cursor = end;
      if end == len { self.system += 1; self.cursor = 0; }
      return self.system == world.count && self.changes.len == 0;
    }
    let end = self.changes.len.min(self.cursor + BATCH);
    for i in self.cursor..end {
      let result = self.changes.slots[i].take().unwrap().apply(world);
      self.record(&mut world.stats, result.map(|_| ()));
    }
    self.cursor = end;
    end == self.changes.len
  }
}

/// Owns the world across yields so a suspended query cannot be invalidated.
pub struct Runner<'w> {
  world: World<'w>,
  tick: Option<Tick>,
}

impl<'w> Runner<'w> {
  /// Start idle with a fully configured world.
  pub fn new(world: World<'w>) -> Self { Self { world, tick: None } }

  /// Read completed state only. A pending tick may have partially updated rows.
  pub fn completed(&self) -> Option<&World<'w>> {
    if self.tick.is_none() { Some(&self.world) } else { None }
  }

  /// Snapshot cumulative work, including the current batch.
  pub fn stats(&self) -> Stats { self.world.stats() }

  /// Execute one standalone change. A busy rejection consumes no turn.
  pub fn apply(&mut self, command: Command) -> Result<Entity, Error> {
    if self.tick.is_some() { return Err(Error::TickActive); }
    self.world.stats.turns = self.world.stats.turns.saturating_add(1);
    let result = command.apply(&mut self.world);
    if result.is_err() { self.world.stats.failures = self.world.stats.failures.saturating_add(1); }
    result
  }

  /// Start or resume a tick. Process at most [`BATCH`] candidates from one
  /// system or [`BATCH`] deferred operations. Call again on `Pending` (no
  /// waker is registered). Finish all work before reporting the first error.
  pub fn step_tick(&mut self) -> Poll<Result<(), Error>> {
    self.world.stats.turns = self.world.stats.turns.saturating_add(1);
    let tick = self.tick.get_or_insert_with(Tick::new);
    if !tick.step(&mut self.world) { return Poll::Pending; }
    self.world.stats.ticks = self.world.stats.ticks.saturating_add(1);
    let result = tick.first.map_or(Ok(()), Err);
    self.tick = None;
    Poll::Ready(result)
  }
}
