# Phase 29 · What survives the crossing?

Save the island at tick 11. The operator still expects a quiet morning. Load it on another machine. At tick 12, who tells her about the bridge?

**0.7.0 headless proof.** Bryan Maynard approved the world model and the Ferry proof. This document specifies the rules and independent acceptance vectors for that proof. “Must” describes a conformance requirement, not a test result. The numeric choices below belong to this fixture, not every world. No production ABI, save format, SDK, or change to [source v1 or LG26](FORMAT.md), [LAP](PROTOCOL.md) or the [village](SPECIALIZATION.md) is implied.

## 1. What must agree?

A definition selects rules and content. An instance has identity and a history. A session is one execution of that instance. It may end without the instance ending. A host provides work, input order and permissions. It need not provide a display, a participant, a model, a heap or a clock to the rules.

Given compatible pinned definitions, identical initial logical state, random streams and accepted tick-indexed commands, compare **canonical state and ordered authoritative events after every completed tick**. Do not substitute final positions, a digest or pixels. Work allowances, observer calls, allocations, host timing and presentation must not enter either result. Distinguish these records:

- State carries everything required to continue, including undelivered messages. Historical archives are optional unless the rules read them.
- Replay input records accepted effects of external authority, not credentials, device timestamps, retries or rejected requests. A replay is run by a trusted harness, never a permission to act in a live session.
- Observations disclose only permitted completed facts. Presentation may interpolate or omit decoration, never decide a consequence.

## 2. Identity

Keep definition IDs in the [existing namespace](FORMAT.md). A host supplies a distinct nonzero 16-byte world ID, in display order, retained across transfer. Reject a duplicate at registration. Independent forks need distinct namespaces; merging or concurrent writers are outside this proof. An object reference is `(world ID, nonzero u64 serial)`. Allocate from 1 in committed creation order. Save the high-water mark, never recycle after retirement, and reject at `u64::MAX` before allocation. A rejected creation consumes no serial. A historical reference can remain meaningful after a live lookup returns `Retired`.

A live handle also checks session incarnation, slot and generation. Never resolve a foreign reference by serial alone. Invalidate handles on retirement or session replacement. Retire a slot rather than wrap its generation. The host must never reuse an incarnation while a handle or grant can survive. Reject exhaustion. Do not serialize handles, addresses, dense indices or credentials. The Ferry has fixed objects: crossing 1, witness 2, operator 3, ferry 4. Their serials and high-water mark 4 are invariant.

## 3. Logical time

Tick 0 is the initial completed state. Tick `n` denotes exactly `n × p/q` simulated seconds, with coprime, positive `u32` seconds numerator and ticks denominator. Source v1 rate `r` maps to `1/r`; no source syntax extension. The Ferry uses `1/1`. Compare integer `u64` ticks. Use checked widened arithmetic for conversion; never round a deadline through a float. Reject an unrepresentable result or next tick, never wrap or clamp. Stopping does not advance time; rebase pacing on resume. A disconnected viewer is not a stopped host.

Order work by `(due tick, phase rank, issuer serial, per-issuer ordinal)` ascending, with unique, checked ordinals in submission order. Reserve serial 0 for world rules. Never use worker finish order. New delayed work targets a strictly later tick. Fixed phases may pass facts forward within the same tick. A message can carry an older fact even when the world has changed.

Only skip an interval if no state, event, accepted input, required intermediate observation or future work differs from ordinary stepping. For the empty prefix of the Ferry, advancing 0→9 changes only the tick and produces nine empty event lists. Stop at 9, not 10. If a caller requires every boundary, step normally. Missing input is not an empty batch. No general skip algorithm is assumed.

## 4. Bounded execution and failure

One non-reentrant owner. At a completed boundary accept exactly one explicit next-tick batch, possibly empty. A sealed host supplies empty batches. Validate the entire batch, capacity and arithmetic before privately latching its values. Caller retains its buffer. An accepted batch must never be resubmitted. While pending accept only resume and lifecycle diagnostics, not fresh input, grants, reads of working state, save or restore. The host may keep its last permitted copy subject to grant expiry.

```mermaid
stateDiagram-v2
  Ready --> Pending: Accept batch
  Pending --> Pending: Yield
  Pending --> Ready: Complete one tick
  Pending --> Faulted: Invariant failure
  Faulted --> Ready: Fresh validated session
```

A Ferry turn consumes a positive `u32` allowance in whole phases, at most four units. Every tick performs four bounded units, including empty phases. A turn never starts another tick. Allowance 1 gives three yields then completion; allowance 4 gives one completion. A zero allowance makes no progress and is rejected. Completion publishes the tick with its full event list exactly once.

| Condition, checked in order where applicable | Diagnostic and recovery |
|---|---|
| Faulted, busy or resume while idle | `Faulted`, `Busy` or `Idle`; replace a faulted session, otherwise call the appropriate operation |
| Zero work allowance | `ZeroBudget`; retry with positive allowance |
| Next tick would wrap or submitted tick differs | `TimeExhausted` or `WrongTick`; do not advance |
| Batch too large, invalid command, absent authority, invalid phase of game | `Capacity`, `InvalidCommand`, `Denied`, `NotApplicable`; correct and retry before acceptance |
| Insufficient known storage before mutation | `Capacity` with resource, required and supplied counts; no partial reservation |
| Violated invariant after private mutation | `Faulted`; publish nothing, discard session and recover from a validated boundary |

Report only the first failure. Do not include hidden facts in denial details. Recoverable rejection changes no state, cursor, grant, events or caller output. A failed ordinary action follows its declared local semantics; no general rollback of a tick is promised by the [portable runner](crates/core/src/runner.rs).

## 5. Events and delivery

An event is identified within a history by `(world, tick, zero-based ordinal)`. For the Ferry, a byte tag determines all roles and payloads from the table in §11. Ordinal is position in emission order. The completed list is valid until the next accepted mutation. Reading is repeatable and does not acknowledge, consume or replay an event. Copy any needed list before advancing. A skipped display frame never skips delivery inside the simulation.

A pending report is durable state, not a host notification. Reserve the delivery slot before sending. Keep its fact and provenance until delivery, then consume it exactly once. The subsequent belief is a separate retained record. A checkpoint excludes the last published list; restoring at tick N exposes state N with no fresh events. Compare event suffixes beginning at N+1. Full replay requires the external inputs or history outside the checkpoint.

## 6. Participation

A participation Composition describes requested relationships, not authorization. The host checks policy independently. Choose unattended, sealed read-only or participatory operation at session creation. Neither sealed mode accepts interventions. No observer is required. Views and action rights are separate. The proof reserves one lease per right, including each view. Revoke a reserved lease before assigning another or wait for its end. For this proof allow one exclusive controller of the operator’s decision channel and one independent permission to repair the crossing. A second exclusive claim fails `Occupied`, never preempts.

A grant binds incarnation, world, principal, target, right, non-reused grant serial and half-open interval of target ticks `[first, end)`. Reject empty intervals, mismatches, expiry and revocation. Grant changes occur only at completed boundaries, before the next batch. Already accepted actions stand. On release or expiry resume autonomy without replacing the agent. Saving confers no access; restore needs fresh grants. Grant status alone has no effect on the Ferry: absent a permitted override, the operator acts autonomously. For observer reads use the completed tick for interval checks. Revocation prevents future reads; it cannot erase facts already disclosed.

Ferry accepts zero or one command per tick: `Repair` on 11 with crossing influence, or `Hold` on 13 with operator control. These are fixed F29/1 input slots, not triggers for autonomous behavior. An authorized `Hold` emits `7` even without a report. It suppresses only a decision on that tick, not the report or the memory. Check authority before applicability. Record only the normalized `(tick, command)` for replay; targets are fixed by command. Duplicate commands exceed the batch capacity. Replaying a recorded history in a trusted test does not open a command channel in a sealed run.

## 7. Individual knowledge

Use a typed crossing condition, not an English string. Both agents initially believe `Open` from direct prior experience at tick 0. The witness observes the collapse firsthand at 10. The operator has no view of the bridge. A trusted report carries `Impassable`, observed at 10 by object 2, addressed to 3 for delivery at 12. On receipt the operator retains the source and original observation time separately from learning time 12. This fixture has one source and accepts it without uncertainty. No other evidence arrives. A repair is unseen by both. Neither a route query nor an observer may refresh a belief from global truth.

What if the warning took longer? Delivery follows the pending report’s due time. Only learning `Impassable` from the witness at tick L gives the operator a chance to request help, on tick L + 1 if representable. A hold consumes that chance without postponing it. The observation time, current crossing and public command slots do not decide when to ask. Tests move delivery to 11 and 17 and expect requests at 12 and 18 respectively; those are counterexamples to a fixed decision date, not additional valid F29/1 checkpoints.

A larger world must specify retention, uncertainty, evidence conflicts and forgetting before selecting those behaviors. No universal memory component or model call is required. Omission of speech synthesis must not remove the message.

## 8. Permitted views

The following are complete allowlists for copied Ferry observations. A read requires a current view grant and completed state. Return `Denied` rather than silently upgrading a narrower view. No world storage references, raw event ordinals, global counts or hidden capacity statistics cross a resident view.

| View | Fields |
|---|---|
| Dock | Completed tick, whether help was requested |
| Operator | Dock fields, operator belief, source and learned tick |
| Research fixture only | Canonical state and ordered events for verification |

The dock projections of warned and unwarned runs must agree through 12. At 13 a public request may distinguish them. Operator views of a repaired and unrepaired crossing must agree through 13. This is an information contract, not isolation against a host that can inspect its own memory.

## 9. Required capacities

| Resource | Ferry minimum and maximum simultaneous use | Recovery |
|---|---:|---|
| Live object identities | 4 | Reject undersized launch |
| Beliefs | 2, one per agent | Replace only on specified evidence |
| Reports in flight | 1 with reporting, 0 without | Consume at delivery; never evict |
| Commands per batch | 1 participatory, 0 sealed | Reject excess before acceptance |
| Events per tick | 3 with reporting, 2 without | Reserve before starting; never truncate |
| Save destination | 64 bytes | Preflight, leave a short destination untouched |
| Restore staging | 1 independent candidate state | Validate before replacement; no alias with live state |

These are counts, not Rust layout measurements. Static schedules and fixed roles need no general heap queue. Transfer buffers, grants and staged storage must be budgeted separately. Report required, reserved, current and peak counts. Resource pressure must never become a reason to forget a fact or change the number of residents.

## 10. Ferry checkpoint candidate F29/1

Only this closed fixture. Exactly 64 bytes, byte-aligned, unsigned integers little-endian, no padding or trailing bytes. World ID is opaque. Fixed rules revision 1 includes the role table, rate, schedule, communication payload and all constants above. No random draws or dynamic creations. A new interpretation requires a new revision. A richer world must also preserve rule/content pins, random streams, allocation progress and all other future-affecting work. Do not infer compatibility from an SDK version.

| Byte offset | Width | Meaning |
|---:|---:|---|
| 0 | 4 | ASCII `FERY` |
| 4 | 2 | Schema 1 |
| 6 | 2 | Rules 1 |
| 8 | 16 | Nonzero world ID |
| 24 | 8 | Last completed tick |
| 32 | 8 | Last allocated serial, exactly 4 |
| 40 | 8 | Report delivery tick, 12 if in flight, otherwise 0 |
| 48 | 8 | Operator learned tick, 12 if warned, otherwise 0 |
| 56 | 1 | Reporting selected, 0 or 1, pinned at launch |
| 57 | 1 | Actual crossing, 0 open or 1 impassable |
| 58 | 1 | Witness belief, same encoding |
| 59 | 1 | Operator belief, same encoding |
| 60 | 1 | Help requested, 0 or 1 |
| 61 | 3 | Required zero |

At a boundary, validate length (`Length`), magic (`Magic`), schema then rules (`Incompatible`), world (`WrongWorld`), boolean ranges and reserved bytes (`Encoding`), reporting selection (`Incompatible`), then invariants (`InvalidState`) and staging capacity (`Capacity`). Reject without invalidating existing grants or output. On success use a new incarnation, no grants, no pending host input or output, and resume at the next tick. The host independently checks provenance and authorization; a structurally valid save proves neither.

Reachability: high-water mark 4. Witness believes closed iff tick ≥10. Actual crossing open before 10, closed at 10, either thereafter due to possible repair. Due is 12 iff reporting and tick is 10 or 11. Operator believes closed iff reporting and tick ≥12, with learned tick 12 exactly then. All inactive time fields are zero. Help requires that belief and tick ≥13; it may be false due to `Hold`. No other conditions are permitted. Given these invariants the fixed schedule and roles reconstruct all remaining work and sources without recording a live queue address.

**Golden checkpoint:** tick 11, reporting, no repair, world ID ending in 01. Change byte 40 to zero and the save must fail `InvalidState`: the future has lost its warning.

```text
46 45 52 59 01 00 01 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 01 0b 00 00 00 00 00 00 00
04 00 00 00 00 00 00 00 0c 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 01 01 01 00 00 00 00 00
```

## 11. The Ferry oracle

Phase order on each tick: (1) apply intervention or latch the one-tick hold; (2) change the crossing, perceive and optionally send; (3) deliver due testimony; (4) decide and publish. Inactive phases do nothing. At 10 emit `1` collapse, `2` witness learns and, only with reporting selected, `3` send. At 11 a repair emits `4`. With reporting enabled, delivery emits `5` at 12, so the next-tick rule in §7 yields `6` request at 13 unless held. The boat is not automatically provided.

| Completed tick | Actual / witness / operator (0 open, 1 closed) | Due | Help | Ordered event tags |
|---|---|---:|---:|---|
| 0–9 | 000 | 0 | 0 | none |
| 10 | 110 | 12 | 0 | 1, 2, 3 |
| 11 | 110 | 12 | 0 | none |
| 12 | 111 | 0 | 0 | 5 |
| 13 | 111 | 0 | 1 | 6 |
| 14 onward | 111 | 0 | 1 | none |

Controls: omit reporting and expect `1,2` only at 10, `110` thereafter, no due time, learning or help. Repair at 11 and expect `010` then `011` at 12 with help still requested at 13. Hold at 13 and expect no help ever, not a delayed request at 14. Combine both commands on their respective ticks and verify both effects. A passive viewer changes none of these sequences.

## 12. Verification requirements

1. **Unit:** table-driven phase and identity checks, zero, last valid and first invalid times, rejection without consumption, slot reuse and grant expiry on the exact boundary.
2. **Integration:** all reporting, repair and hold combinations. Attach and remove views; compare permitted projections. Restore before and after delivery; verify no duplicate notification. Compare accepted inputs with a fresh authorized replay.
3. **Performance:** baseline before setting release ceilings. Record toolchain, target, optimization, workload, warmup, repetitions, state and staging bytes, peak counts, latency and throughput for stepping, observation and restore separately. Distinguish bare-metal builds from board measurements.
4. **Stress:** cycle creation, grant churn, revocation, queue saturation, long idle runs and repeated restore. Prove resource recovery and exactly-once delivery. Exercise every capacity one below and at requirement.
5. **Diagnostics:** all truncations, trailing data, invalid flags and unreachable combinations. Check first error, unchanged sentinels and valid retry. Inject a post-mutation fault; never publish it.
6. **Conformance:** compare independently expected canonical bytes and ordered tags per tick in native Rust and Wasm at allowances 1, 2, 3, 4 and mixed. Cross-restore in both directions, including the golden vector. Strictly build AArch64; do not claim execution without a runner.
7. **Specialization:** compare selected and omitted report, control and observation paths against positive controls. Inspect generated or linked evidence, imports, exports and dependencies, not just file sizes. Removing a viewer must not remove communication.

The [island walkthrough](https://github.com/bsgbryan/legion/wiki/Validation#the-island-experiment) adds later host and perspective checks. They do not belong in a claim about the headless fixture.

## Measured proof

From a trusted checkout with [prerequisites](README.md#validation), run `make test_world` for the probes, `cargo test --locked -p legion-gameplay` for boundary, failure and stress cases, or `make test` for both plus the workspace gates. The owner uses a static schedule, no random draws and no model. Use separate `Epochs` issuers only for isolated hosts that cannot exchange live tokens. The host must own world registration and keep its issuer across restores. Commands are normalized by the host; the fixture does not authenticate users or store a replay archive.

The [Rust harness](tests/ferry.rs) and [independent oracle](tests/ferry.ts) compare all 64 checkpoint bytes, event count, ordered tags and zero slack. Eight flag combinations × five allowances (1–4 and mixed) × 15 boundaries give 600 cases per profile and target. For each profile, transfer 600 records in each direction at the saved boundary and 560 through the next tick. Check the documented golden vector independently. Absence of a dock viewer is not absence of test instrumentation.

| Profile | Named native paths checked by `nm` | Wasm bytes in one run |
|---|---|---:|
| full | Send, authorize command, project dock view | 11,144 |
| quiet | Send only of those three | 6,770 |
| silent | None of those three | 2,965 |

These are linked test probes, not a general claim that arbitrary Rust has been stripped. WebAssembly checks behavior, zero imports, only the `ferry` function plus allowed memory metadata, and ≤16 KiB per probe. Bare-metal AArch64 is a library build, not execution. No production persistence, browser integration, graphics, audio or hardware validation.

**Native baseline before setting budgets:** Darwin arm64, rustc 1.100.0-nightly c656540d6, optimized fat LTO, 1,000 warmups then median of five 100,000-operation batches. One run took 3.231 ms for explicit empty submission plus a four-phase turn (overwhelmingly idle), 0.562 ms for a permitted copied dock view and 1.708 ms for repeated tick-11 restores. Equivalent amortized rates: about 31, 178 and 59 million operations/s respectively, not tail latencies. Allow 100 ms per median batch as a coarse host regression ceiling, not a real-time deadline. Owner size 672 bytes (limit 1,024), logical staging value 96 bytes (limit 128), excluding stack temporaries, caller buffers and the epoch issuer. Bun 1.4.5 and TypeScript 5.7.3 on the same machine checked Wasm; no Wasm speed claim.
