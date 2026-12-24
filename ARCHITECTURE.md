# How many turns does it take to play one tick?

You’ve just spent your last silver key. The door is still locked.

For a player, that’s a bug. For a programmer, it’s an interesting question: **when is somebody allowed to look?**

There are two answers worth keeping separate. The door operation must spend the key and unlock the door together, or do neither. And even after the door opens, the rest of the village might still be working through the same instant of game time. We don’t want to hand the renderer half a village.

[Try the portable runner](#seventeen-counters-three-turns) · [Trace a village tick](#now-try-the-door) · [Choose an interface](#which-interface-do-i-want)

## Where the work happens

Imagine an author saying “Give the player a second gate.” There’s work we’d like to do once, while building the game, and work we’ll need to do every time someone tries a key. Which side should have to look up the meaning of *gate*?

```mermaid
flowchart TD
  Author[Author or external agent] --> Review[CLI and LAP review]
  Review -->|Independent human decision| Source[Accepted definitions and lock]
  Source --> Check[Check contracts and both targets]
  Check --> LG[LG26 requirements]
  LG --> Compiler[Closed village compiler]
  Pins[Trusted implementation pins] --> Compiler
  Compiler --> Rust[Selected Rust and layout]
  Compiler --> Content[Approved content and replay identity]
  Rust --> Link[Trusted local compilation]
  Gameplay[Portable gameplay functions] --> Link
  Link --> Sim[Specialized simulation]
  Content --> Sim
  Host[Host input and pacing] --> Sim
  Sim -->|Completed observations| Host
```

The running door doesn’t know what the author called it. It knows which key count and lock flag it owns. That is why changing an alias doesn’t require the player to carry a dictionary of all the names we considered.

The arrows above show **information flow**, not Cargo dependencies. In particular, a tool that can inspect generated Rust cannot authorize or launch compilation. Here’s the actual package graph. An arrow means “depends on”.

```mermaid
flowchart TD
  CLI[legion-cli] --> Compiler[legion-compiler]
  CLI --> Authoring[legion-authoring]
  Compiler --> Authoring
  Authoring --> Composition[legion-composition]
  Core[bsgbryan-legion]
  Gameplay[legion-gameplay]
```

Those last two boxes are deliberately independent. The portable entity-component system (ECS) can walk a changing population. The specialized village knows every participant at build time and calls selected gameplay functions directly. It **doesn’t** run that ECS inside the generated simulation. A static layout saves us dynamic lookups here; it doesn’t solve arbitrary spawning, despawning or dynamic queries.

## Seventeen counters, three turns

Let’s start with something less exciting than a blacksmith. Seventeen counters. Why seventeen? Because sixteen would let an off-by-one bug hide behind two beautifully full batches.

In [the portable probe](tests/probe.rs), every counter starts at its row number. Each tick replaces it with three times its previous value plus one, wrapping at 32 bits. Counter 16 should go from 16 to 49, then to 148. The runner visits at most eight candidate rows of one system per call. Imagine stopping after each one:

| Call to `step_tick()` | Candidate indices visited | Result | Can the host borrow the world? |
|---:|---|---|---|
| 1 | 0–7 | `Pending` | No |
| 2 | 8–15 | `Pending` | No |
| 3 | 16 | `Ready(Ok(()))` | Yes. Counter 16 is now 49. |

The first sixteen changes were real. They just weren’t ready to be observed from outside the runner. A **turn** is one bounded piece of work. A **tick** is one completed advance of simulation time. A display frame is a host choice; it needn’t be either of those.

Run `make test_conformance` with the [workspace prerequisites](README.md#validation). It compares 17 counters at 65 boundaries, including tick zero: **1,105 values** on each target. [The independent expectation](tests/compare.ts) also checks invalid indices. This is a replay test, not a speed measurement.

### Portable Rust API: keep the next call honest

The Cargo package is `bsgbryan-legion`; its Rust library is `legion`. Start with [the actual caller](tests/probe.rs). `RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps -p bsgbryan-legion` builds the full reference at `target/doc/legion/index.html`.

| Task | Call and contract | If something goes wrong |
|---|---|---|
| Give a world some storage | Create a `Store<T>` and register it with `World::register`. The world borrows the store. Use a unique `Component::ID` in 0–7. | An ID collision is `DuplicateId`. An unregistered Rust type can’t borrow another type’s column. |
| Find participants | `spawn`, `insert`, then `query::<T>()`, `and::<U>()` and `matching`. Match by identity, not coincident row numbers. | `ForeignQuery` or `Stale` means the handle isn’t valid here. Don’t persist boot-local handles. |
| Schedule a rule | `add_system` before handing the world to `Runner::new`. Callbacks may edit values but must defer structural changes through `Commands::push`. | The 16 command slots are shared by the whole tick. Handle `CommandsFull`; a return error isn’t a rollback. |
| Advance | `step_tick()` visits up to eight candidates from one system or up to eight deferred commands. The host must schedule another turn on `Pending`; there is no registered waker. | `completed()` is `None` while busy. `apply` returns `TickActive` without spending a turn. Don’t restart the tick. |
| Observe | After `Ready`, inspect the result and `completed()`. `stats()` is cumulative, including work in flight. | `Ready(Err(e))` reports the first error **after** finishing the work. Earlier successful mutations remain. Don’t blindly replay the input. |

[World and store reference](crates/core/src/lib.rs) · [Runner and command definitions](crates/core/src/runner.rs) · [Failure and recovery tests](crates/core/src/tests.rs)

Here’s why the error distinction matters. Imagine a deferred list that destroys an entity, creates a replacement, attempts a change using the old identity and then creates one more entity. The stale change fails. The last creation still runs. The [test](crates/core/src/tests.rs) expects two live entities and an error, not a pristine copy of the old world.

## Now try the door

The generated village has a different API and a smaller unit of work: **one rule per turn**. A host submits one input word, then resumes until completion. It mustn’t submit the same keypress again just because it has another chance to draw.

```mermaid
sequenceDiagram
  participant H as Host
  participant V as Village
  H->>V: Submit gate interaction once
  V-->>H: Accepted
  H->>V: Step one rule
  V-->>H: Pending
  H->>V: Try to read the lock
  V-->>H: Unavailable
  loop Until complete
    H->>V: Resume without new input
    V-->>H: Pending or complete
  end
  H->>V: Read completed key and lock state
  V-->>H: Zero keys and unlocked
```

What if a player has no key? [`unlock`](crates/gameplay/src/lib.rs) checks the lock, computes the new key count and prepares both writes before touching either destination. If preparation fails, both values stay put. No full-world snapshot is needed. This guarantee belongs to that reviewed operation, not to every callback you could put in a `Runner`.

### A small stateful Wasm experiment

Run `make test_specialization` **only in a trusted checkout**; it compiles and runs generated code. The following is a call trace for `target/phase28/village/host.wasm`, not JavaScript SDK syntax. [The real Bun caller](tests/specialization.ts) checks the function signatures first.

| Call | Expected result | What it tells us |
|---|---|---|
| `reset(10)` | `1` | A fresh village with a ten-point crystal. |
| `read(5)`, `read(6)` | `1`, `1` | One key, one locked north gate. |
| `submit(2)` | `1` | North gate interaction latched. |
| `step()` six times | `0` each time | More rules remain. No new input. |
| `read(6)`, `submit(2)` while pending | `4294967295`, `0` | No partial observation or duplicate submission. |
| Seventh `step()` | `1` | The full village tick is complete. |
| `read(5)`, `read(6)` | `0`, `0` | The key was spent and the gate opened. |

Read unsigned words with `>>> 0` in JavaScript. The unavailable sentinel overlaps a valid numeric value; rely on completion, not the sentinel alone. A one-door build can finish in a single turn. **Never bake seven calls into a game loop.** See the [full input, event and read-index contract](SPECIALIZATION.md#run-one-tick). Neither these fixture exports nor the indexed replay probe are the Frea SDK.

## Which interface do I want?

| I want to… | Start here |
|---|---|
| Change a mechanic without granting write access | [Authoring walkthrough](AUTHORING.md) and [LAP operations](PROTOCOL.md#operations) |
| Understand why a dependency or replay changed | [Source, lock and LG26 specification](FORMAT.md) |
| Compare selected code with actual artifact evidence | [Specialization experiment](SPECIALIZATION.md#inspect-the-outputs) |
| Add a system to a dynamic world | [Portable Rust example](tests/probe.rs) and [core API](crates/core/src/lib.rs) |
| Design a future host integration | [Proposed host ABI](https://github.com/bsgbryan/legion/wiki/Host-ABI), not a shipped interface |

If you want a second experiment, try the same keypress in `crystal/host.wasm`. Should a game that has no doors spend a turn deciding whether to open one? The [host tests](tests/specialization.ts) expect it to reject the input without advancing time.

## A world without a player

The ferry operator takes a packed lunch to work. By noon there’s a queue halfway up the hill. The bridge washed away last night. Why didn’t she bring help?

Before you call that a planning bug, ask **who told her about the bridge**.

Bryan Maynard’s direction for Legion is to describe a world independently of its audience. A sealed simulation with no outside commands is a complete use case. A game can add objectives, challenges and ways to participate through Compositions. The island below is our first shared destination. **0.7.0 runs the headless crossing and one decision, not the whole island.** The door experiment above establishes a completed-tick boundary, not perception, persistence or a production host interface.

### One crossing, three different facts

| Question | Island example | What would go wrong if we conflated them? |
|---|---|---|
| What happened? | The crossing became impassable. | A merchant’s outdated map could let a cart cross empty air. |
| Who knows? | A witness saw it. The operator still expects a quiet day. | Replanning from global truth gives every resident instant news. |
| Who may see or do what? | An authorized researcher can inspect both beliefs. A visitor may only see the queue. | A wider camera becomes an unintended source of information or control. |

```mermaid
flowchart TD
  W[Completed world facts] --> P[Agent perception]
  P --> B[Beliefs and memories]
  B --> D[Bounded decisions]
  D --> A[Actions and messages]
  A --> N[Next world transition]
  C[Authorized participant commands] --> N
  W --> V[Permitted observations]
  V --> H[Host presentation]
```

Cover the bottom branch to the host. The witness can still warn the operator. Cover the participant commands too. The ferry can still leave. A host supplies execution time, not a requirement that somebody press a button.

### Participation is a Composition

An observer, a controller and an inhabitant have distinct identities. A Composition describes their relationship; the host must independently authorize it. Following a merchant with a camera grants no right to steer the cart. Conversely, a permitted instruction to change course need not reveal the merchant’s private memories.

A proposed first handoff: grant control at a completed boundary, expire it at another, reject commands from the old grant and resume autonomous decisions without replacing the inhabitant. Decide before implementation how competing controllers, queued actions and unfinished promises behave. Leaving a view must not implicitly despawn anyone. A sealed run has no intervention channel; introducing a participant changes its input history. Compare against a replay of that history, not against an untouched island.

### What travels between hosts?

Start with a compatible checkpoint, the same pinned rules, time policy, seeds and ordered commands. Require the same logical state and ordered events at each completed tick, including decisions still scheduled for the future. Preserve durable identities, relationships and relevant memories, not process pointers, GPU handles or an assumption that all residents know the truth. Recheck host permissions on restore. Reject an incompatible checkpoint without replacing the running world.

A road over a stream and a path under it may occupy the same square on a map. Preserve elevation and connectivity in the world. Let a top-down view choose a layer and a 3D view draw the arch. Neither gets to invent a shortcut. Compare reachable actions and permitted information as well as positions. A 3D renderer can leak a hidden route through a reflection; a 2D map can leak it through an icon.

**Scale three things separately.** Fewer sparks change presentation. A faster search needs evidence that it preserves required answers. Fewer residents change the world. If a host cannot fit its required state, explain the shortfall rather than quietly evicting the ferry operator.

### The Phase 29 contract

[The Ferry](WORLD.md) has one trusted owner. [The caller](tests/ferry.rs) registers the fixture identity by convention, supplies fresh epochs, launches with preflighted counts and submits an explicit batch. [The owner](crates/gameplay/src/ferry.rs) borrows its private state across four phases; only the final phase publishes. The fixed schedule needs no dynamic queue or ECS scan. The separate [identity](crates/gameplay/src/identity.rs) and [time](crates/gameplay/src/time.rs) primitives exercise reusable slots and variable deadlines for less constrained cases.

A `Repair` changes the crossing, not the report. Delivery changes a belief, not the crossing. A dock read copies a tick and a public request flag, not the operator’s account. The trusted harness can inspect more; do not hand its save or research access to an observer. See [the evidence and limits](WORLD.md#measured-proof).

Before a host SDK fixes the wrong assumptions in place, specify identity and grant lifetimes, ordering of simultaneous actions, simulation time and pause policy, capacity and exhaustion, observation filters, checkpoint compatibility and recovery. Include a no-viewer case and a denied action for every proposed control path. The existing source, LG26, LAP and fixture exports do not acquire new semantics from this proposal.

### A Life of Her Own · 0.8.0

Move the warning a tick later. When should the operator ask for help? In the original [Ferry scenario](WORLD.md), 13 is the expected answer for learning at 12. The [decision rule](crates/gameplay/src/knowledge.rs) now offers one chance at the learning tick + 1. `Hold` suppresses it rather than postponing it. Even in prototypes, schedule the stimulus, never hard-code the decision.

The separate [headless river fixture](RIVER.md) gives [Mira](crates/gameplay/src/river.rs) immutable world facts for each tick and gates requests by what she can perceive. An emergency takes precedence over an accepted obligation, which takes precedence over personal time. She commits to a plan before the boat moves. Her **believed chart** guides the choice of release spot; [geography and the actual current](crates/gameplay/src/geography.rs) determine the landing. With the old chart she can aim for Willow from spot 4 and reach Reeds instead.

These are directed routes and structured requests, not 3D or current physics, NPC speech or sound. The [compiler](crates/compiler/src/river.rs) generates Rust aliases only from closed, in-memory river examples. There’s no village or LG26 bridge and no production host interface.

Continue with [how news travels](https://github.com/bsgbryan/legion/wiki/Architecture#who-told-the-ferry-operator), [procedural presentation](https://github.com/bsgbryan/legion/wiki/Hosts#one-fire-many-expressions) and [the island experiment](https://github.com/bsgbryan/legion/wiki/Validation#the-island-experiment).

### Something Worth Seeing · 0.9.0

A mailbox is not a memory. The [extended owner](crates/gameplay/src/curiosity.rs) wraps the river, not the viewer. The trusted caller supplies one claim and the later circumstances of hearing it. After delivery the slot holds testimony rather than another copy of the message. One logical writer advances all four phases, without a host callback or a second clock.

```mermaid
flowchart TD
  Offer[Reserve account] --> Due{Heard when due?}
  Due -->|No| Retire[Keep replay watermark]
  Due -->|Yes| Heard[Heard account]
  Heard --> Fresh{Fresh next turn?}
  Fresh -->|No| Retire
  Fresh -->|Yes| Ask[Open question]
  Ask --> Choice[Consider after preferences]
  Choice --> Evidence{Relevant firsthand evidence?}
  Evidence -->|Yes| Retire
  Evidence -->|No| Fresh
```

The claim can change an exploratory choice. Only the ordinary notice path writes personal experience. A point bonus on the location would blur those causes and might let repeated claims manufacture a favorite. For a second simultaneous conversation, revisit ordering, capacity and speaker-specific replay before expanding the single stream. See [the exact wire layout](RIVER.md#riv2--trusted-fixture-only) for the difference between received and unresolved.

### The Empty Place on the Dock · 0.10.0

A camera can show the same empty boards at closing time in all three cases. A single occupancy bit would erase both an earlier visit and a gap in the watch.

```mermaid
flowchart TD
  End[Service closes] --> Seen{Recognized at any sample?}
  Seen -->|Yes| O[Observed]
  Seen -->|No| Full{Known person and complete watch?}
  Full -->|No| U[Unknown]
  Full -->|Yes| A[Absent]
  A --> Expected{Expected before close?}
  Expected -->|Yes| Q[Keep first question]
```

The host keeps the live issuer. `Regular::sample` checks the arrival, then latches coverage using the boat position before movement. The owner commits private evidence with Decide, once, even across yields. Seeing someone wins over gaps; otherwise one missed sample vetoes absence. The [record](RIVER.md#the-empty-place-on-the-dock--0100-contract) stores a historical serial, not a live handle. One slot deliberately loses other routines. Revisit capacity and simultaneous arrivals before modelling a crowd.

## What Did You Have in Mind? · 0.11.0

The [four responsibilities](AUTHORING.md#division-of-responsibility) keep a missing implementation from voting on the author's behalf. A fixed public semantic projection joins the village and river for **discovery only**. The village approval set is unchanged. `design.packet` has no project input; `design.review` goes through the ordinary checked snapshot. Neither feeds a proposal directly into a compiler. Semantic prerequisites order a reuse sketch, not a simulation tick. Source-level requirements, reviewed executable bindings and linked evidence remain separate.

For example, one pickup has two computations. Granting capacity and consuming the crystal must agree even if drawing the flash fails. The latter may use a different execution domain; neither has a reviewed GPU path here. An effect label is insufficient to establish numerical equivalence, availability or speed. See [design-1](PROTOCOL.md#design-investigation--design-1).
