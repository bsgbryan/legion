# A Life of Her Own · Legion 0.8.0

A tree catches the evening light once. Tomorrow the sky is grey. Does Mira still want to visit that bend? Before running `cargo run --locked -p legion-gameplay --example evening`, predict whether she’ll change where she cuts the engine after the current changes. No model, player, wall clock, graphics or network is required.

Bryan Maynard chose to author dispositions, not assign a favorite, and to distinguish accepted work from personal time. Mira (ChatGPT) created [the captain](MIRA.md). This is a small compiled experiment with those choices, not a model of human psychology. Fixture constants below are testable design choices, not permanent preferences for an island game. No relationship to the old Ferry save encoding is implied.

## Before the ferry moves

```mermaid
stateDiagram-v2
  Free --> Waiting: Unsafe water
  Waiting --> Committed: Safe and interested
  Free --> Committed: Opportunity
  Free --> Settled: Decline
  Committed --> Powered: Depart
  Powered --> Drifting: Cut engine
  Drifting --> Landed: Current
  Landed --> Settled: Return
  Committed --> Settled: Interrupt
  Settled --> Free: Daylight
```

The dock looks the same while waiting, staying home or already committed. Load one of each. On a safe evening with energy, no duties and a novel route, expect respectively a choice, silence or departure. A restored commitment must not emit a second choice. All travelling states can be interrupted, even those without a drawn arrow. The graph is not a tick schedule.

## Rules revision 1

The [owner](crates/gameplay/src/river.rs) is a single trusted writer. One instance has a nonzero world ID, a fixed captain and one ferry. Place numbers persist within that world; recognizing one is personal. No dynamic creation, duplicate worlds under the same ID, random draws or grants. The host owns provenance, view authorization and the ordered stream of world samples. Keep that stream for replay. One logical tick is one discrete step; the example does not model distance or real transit times. No skipped ticks. A viewer is a read, never a sample.

On a completed boundary submit exactly the next checked u64 tick and one copied `Frame`. This is a trusted world fixture, not a public command interface. `evening`, `rested`, `clear`, safety, known closure mask, `working` and accepted `obligation` are immediately available. `passenger` and `emergency` reach her only when `informed`. Light and current are private physical inputs. False means absent, not toggle. No forced destination, attachment, outcome, test switch or expected tick in the decision. `Turn` rejects wrong time, overflow and resubmission. Resume with positive whole-phase allowance; zero is retryable. While pending, reads, saves and restores return busy. A fault discards the session. Never publish partial events. Each sample completes four units:

1. **Input:** clear transient duties. Acceptance already cleared the trace.
2. **Sense:** only at a landing, sample visible light unless listening. Neither masking nor inattention teaches light or darkness. Store an episode before considering recall.
3. **Deliver:** select the highest applicable reason: perceived emergency, accepted obligation, perceived ordinary request while working. An off-duty request alone cannot interrupt. This models yielding personal time, not rescuing or transporting a passenger.
4. **Decide:** one transition. Daylight reopens the evening choice. At the dock, settled means no new personal decision this evening. Duty or fatigue settles it. Unsafe water before commitment means wait and reevaluate. If free, choose among known-open landing routes. Commit before moving. A duty, end of evening, unsafe water or known target closure interrupts a committed or active trip by immediate safe recall (an explicit simplification, not simulated propulsion). Otherwise use the chart, power to a release spot, cut the engine, drift one edge, sense and return. `engine` is true only at the powered release boundary. A new evening requires an intervening daylight sample.

[Geography](crates/gameplay/src/geography.rs) uses dock 0, Willow 1, Reach 2, Reeds 3, spots 4–6. Spots map to 1,2,3 normally and 3,1,2 after the shift. Slots 7–15 are reserved, not destinations. The chart starts normal. A navigational fix on arrival distinguishes the two possible charts from the actual route, independently of seeing sunlight. Before that, changing an unseen current cannot change planning. Closure bits restrict plans; they are not physical barriers to the current.

## What an experience changes

Imagine someone finishes speaking just before the light reaches the Western Reach. Would Mira notice? The fixture supplies two independent facts in the copied `Frame`: `exchange_accepted` means an agreement to listen is active, and `speaking` means speech is audible now. Only their overlap occupies attention. Neither a passenger nor an agreement during a pause suffices. This competes with incidental light, never navigation or duty delivery. An informed emergency still interrupts; unheard distress does not. No speaker identity or dialogue model is implied.

Both fields default to false (use `..Frame::default()` or supply both in exhaustive Rust literals). Resupply them each sample, including after restore. No pending conversation lives in `RIV1`. A pause before Sense must be in the submitted sample, not a replacement during a yield. There is no catch-up observation. Compare probe cases 3 (ordinary), 4 (masked), 6 (listening), 7 (pause) and 8 (speech alone). Only 4 and 6 omit notice and leave learning bytes 33–74 unchanged. In the full profile she then explores Willow instead of returning to the Reach.

Noticed landings set a recognition bit and push (place, light and sky) into the latest eight episodes, newest first. The ninth deliberately forgets the oldest detail. No resource failure evicts knowledge. The summary persists. Per landing, confidence about light under clear skies gains one for light and loses one for darkness; cloud leaves it untested. In the full profile an enjoyable light observation adds two to attachment; observed darkness under clear skies subtracts one. Grey cloud alone never erases it. These are bounded u8 strengths with saturation, not wrapping counters or universal rewards.

Positive attachment plus one for a positive expectation under clear skies competes only after the safety and duty gates. Compare widened scores, tie by ascending local place ID. With no positive candidate explore the first unrecognized available landing, otherwise stay home. Thus the first exploratory tie is deliberately biased toward low IDs; a first trip alone proves nothing about preference. After otherwise equivalent visits, moving the only enjoyed light to another landing moves the later cloudy choice. A three-dark-landings control leaves no favorite. The fixture does not yet infer places from terrain, simulate sound or discover new categories of pleasure.

## Completed records

Trusted diagnostics expose at most two ordered tags per tick: 1 commit, 2 power, 3 cut engine, 4 arrive, 5 notice, 6 return, 7 distress, 8 obligation, 9 work request, 10 other recall. Only notice can precede another tag. The fixed two-entry trace faults on internal overrun. Public `view()` copies only completed tick, position and engine. Do not send internal save or trace to a resident.

`RIV1` is exactly 80 unaligned bytes for tests. No migration from [F29/1](WORLD.md), which remains a separate 64-byte proof. Match world and specialization. No temporal history authentication or hostile input support. Structural validation does not prove full reachability.

| Offsets inclusive | Meaning |
|---|---|
| 0–4 | ASCII RIV1; attachment selected 0/1 |
| 5–20 | World u128 big endian |
| 21–28 | Completed tick u64 little endian |
| 29–32 | Position, target (0 absent), activity codes Free/Settled/Waiting/Committed/Powered/Drifting/Landed = 0…6, believed shifted chart 0/1 |
| 33–34 | Recognized landing bits, u16 little endian |
| 35–50 | 16 attachment bytes; zero for omitted or unrecognized slots |
| 51–58 | Eight expectation slots indexed by place, unrecognized slots zero |
| 59–74 | Eight two-byte episodes: place, flags bit 0 light and bit 1 clear; packed prefix, empty pairs zero |
| 75–79 | Reserved zero |

Restore checks completed boundary, length, revision/profile, world, then encoding and local invariants before replacement. Reject inconsistent routes, invalid activity, impossible bit masks, gaps and nonzero unused fields without changing live state or events. Before all eight episode slots fill, replay the retained observations to verify the learned summaries. A full ring may have earlier forgotten evidence, so do not reconstruct its summaries from the surviving suffix. No prior event is emitted on success. Resume at the next tick; never serialize an in-progress turn. The fixed capacities require no dynamic storage negotiation. Staging and caller bytes are separate from the owner.

## Authoring and checks

`crates/composition/src/river.rs` binds seven facets under Evening Drift. `crates/compiler/src/river.rs` checks the closed in-memory graph and emits a reviewed Rust type alias; the implementation is hand-written portable Rust. The fixed schedule, exact capacities and bindings are not interpreted at runtime. The alias itself adds no storage. `no_attachment` omits that facet and its update path but retains zeroed slots for the fixed record. `omitted` emits no simulation. No new LG26, LAP, general catalog provider or host ABI. No permission to execute project text.

From a trusted checkout with the [build prerequisites](README.md), run `make test_river` and `make test`. Inspect `tests/river.ts` for independent positions, targets and ordered events and `tests/river.py` for generated source, linked controls and budgets. Compare all bytes separately across native and Wasm and cross-restore suffixes. Prediction: after the first lit visit, a changed current takes the old route to Reeds; next time spot 5 returns to Willow. Mask the light on an initial Reach visit and the later choice changes. Move dusk, suppress a signal, remove attachment, break a save. No logic in the inhabitant may consult the test case.

## Measured proof

One local `make test` run, macOS arm64, rustc 1.100.0-nightly c656540d6, optimized single codegen unit, fat LTO on probes, panic abort. 100 warm-up voyages of 18 ticks, then median of five batches each with 6,000 starts and 108,000 ticks. Host budget 100 ms per batch, 1 KiB owner, 32 KiB per Wasm test artifact. These are regression ceilings, not hardware predictions. Owner excludes stack, transfer buffers and test harness.

| Profile | Owner | Native batch | Wasm probe | Boundaries per target | Cross-restores per direction |
|---|---:|---:|---:|---:|---:|
| full | 128 B | 1.599 ms | 6,355 B | 774 | 5,904 |
| no_attachment | 128 B | 1.699 ms | 7,199 B | 702 | 4,752 |
| omitted | no owner | not run | 189 B | no simulation | none |

Before adding the two sample fields the native owner measured 112 B. It now costs 16 B more on this build; the checkpoint remains 80 B. The timing workload uses ordinary voyages; stress alternates listening and pauses every 18 ticks. The reduced probe was larger. Don’t infer selection from size. The harness checks the alias, inspects native symbols (`choose` in both active profiles, `learn_attachment` only in full), exercises behavior including omission and verifies Wasm imports and allowed exports. That is not a symbol-level proof of removal inside stripped Wasm. The 180,000-step stress loop per selected profile checks rejection under load and 10,000 save cycles. Separate Rust tests exercise visibility, saturation, FIFO replacement and malformed records. AArch64 library compilation is not execution. No Raspberry Pi or browser performance claim.

## Something Worth Seeing · 0.9.0 contract

What if someone mentions the light Mira missed? Bryan Maynard chose fallible testimony, curiosity before unguided exploration but after positive personal preferences, and a separate research checkpoint. This is the contract for the extended fixture, not a change to River or an SDK. The unnamed speaker is not a new authored inhabitant.

One trusted owner submits a copied Frame as before. When submitting tick T it may also reserve one Account: a nonzero local u8 speaker claims light at landing 1…3 at observation tick O (1 ≤ O ≤ T), to be spoken at D > T. This typed assertion need not be true. Never check the physical light to authenticate it. Age is measured since O, not receipt. An account is fresh for ages 0…23 ticks (four six-step example voyages, a fixture budget, not a clock schedule). Require D − O < 24. No deadline addition or wrap. One slot covers transit, receipt and investigation. Check turn/time, validity, occupancy, then replay before mutation. Reject O no newer than the last completed account’s observation, even from another source: this small fixture orders one stream, not multiple independent witnesses. A busy slot, even on its last boundary, rejects a competing reservation without consuming the tick; retry without it or send newer evidence later. Copy inputs remain caller-owned. No implicit queue.

1. Input forgets a stale account before any choice. A fresh account heard on a previous boundary becomes a question: might I see that light? This disposition is specific to reports of interesting light, not a truth judgment.
2. Sense retains the ordinary attention rule. Only an actual notice at the reported place can answer a question: light, or observed darkness under clear skies. Cloudy darkness, masking, listening, a different landing or mere arrival cannot. An answer concerns this visit, not the speaker’s honesty. Normal firsthand learning is unchanged.
3. Deliver consumes due speech once. Both an accepted exchange and audible speech are required. Otherwise discard the message without learning. Receipt alone never changes recognition, expectation, attachment, episodes or chart. No report rewrites an existing plan.
4. Decide preserves all duty, rest, availability and safety gates. Among open routes, choose an existing positive preference first, then an open question, then ordinary novelty. A commitment survives loss of curiosity; interruption alone does not answer anything. View and ordered tags remain unchanged. Inspect account stages only in trusted research saves, never through the camera.

Valid: offer at 5 about the Reach at 5, hear at 6, consider at 7. Invalid: offer at 5 about 6, or deliver at 5. A silent delivery cannot create a question. Move the report and the first eligible decision moves; neither number is a gameplay condition.

### RIV2 · trusted fixture only

Exactly 104 unaligned bytes. Offsets 0–79 follow RIV1 except magic RIV2. No migration or cross-reading; retain the original profile, world, timing and canonical state checks. The suffix uses little-endian integers:

| Bytes | Meaning |
|---|---|
| 80 | 0 empty, 1 in transit, 2 heard, 3 wondering |
| 81–82 | Speaker and claimed landing; both zero when empty |
| 83–87 | Reserved zero |
| 88–95 | O; when empty, the last retired O (zero initially), for replay suppression only |
| 96–103 | D, also actual receipt time when heard; zero when empty |

O cannot exceed completed time. A retired O must precede it. Active records require valid identity, landing and chronology, freshness now and at D, and respectively D greater than, equal to or less than completed time. Restore only when idle; check length, revision/profile, world and structural invariants before replacement. No prior events on success; no mutation on error. Structural validity does not establish history. The single latest O subsumes older replay markers. RIV1 reserved bytes stay zero. No conversation transcript, speaker biography or viewer state is stored.

### Selection and verification

Use `river::selected(attachment, true)` with `river::selection(true)` for the three extra facets: Receive an Account, Wonder About Something and Investigate a Question. They share one logical slot. `Curious<A>` wraps the same four phases with a private interest handler. The old `River<A>` uses a zero-sized handler. The compiler emits closed aliases, not a new manifest format. `curious` selects both curiosity and attachment; `explorer` omits attachment. `full` and `no_attachment` retain their original RIV1 meanings. `omitted` still emits nothing. The test-only input is a four-byte header followed by a profile-sized save; output is the save and eight trace bytes. RIV2 uses 13 input words instead of 10. Do not mix probe signatures.

Run `make test_river`. At case 9 the first visit teaches nothing, but the later claim leads to the Reach. In 10 the same speech opportunity goes silent and she explores Willow. Change the claim to Reeds (11), mask the answer with cloud then try again (12), or supply clear darkness (13). Compare the whole account suffix and subsequent route, not just the final dock. The positive claim in 11 need not reflect the original light. No camera or resident can read this diagnostic transport.

Local pre-version-bump `make test`, macOS arm64, rustc 1.100.0-nightly c656540d6, same budgets and sampling as [the original proof](#measured-proof). RIV1 benchmarks use case 0; RIV2 uses case 12, including submission. These different workloads cannot isolate the cost of a question.

| Profile | Owner | Save | Native median | Wasm probe | Boundaries per target | Cross-restores per direction |
|---|---:|---:|---:|---:|---:|---:|
| full | 128 B | 80 B | 1.888 ms | 6,336 B | 774 | 5,904 |
| no_attachment | 128 B | 80 B | 1.613 ms | 7,134 B | 702 | 4,752 |
| curious | 160 B | 104 B | 1.970 ms | 8,467 B | 1,170 | 8,406 |
| explorer | 160 B | 104 B | 3.411 ms | 9,458 B | 1,098 | 7,254 |
| omitted | none | none | not run | 189 B | none | none |

Native linked controls check delivery, choice and learned attachment separately. Wasm checks imports, exports and behavior, not internal symbol absence. Each active profile runs 180,000 stress ticks and 10,000 save cycles; the extended profiles contend for the occupied slot and recover after silent delivery. A separate 1,000-cycle test hears reports, rejects repeated offers through expiry and restores the watermark. No physical board or browser timing claim.

### Watch the choice

Run `cargo run --locked -p legion-gameplay --example story`. The first evening Willow is closed. Each later departure has all three routes open. Predict the second destination before reading the observations. The trusted narrator uses completed events and RIV2 bytes, never a camera feed. Compare the silent delivery to the heard one, then look for the difference between darkness and cloud. If hearing alone raises attachment, run `make test_river` and compare bytes 33–74 at receipt against the previous boundary. Restore before delivery and replay the same hearing conditions, not another offer.

## The Empty Place on the Dock · 0.10.0 contract

Two empty mornings. On one Mira watches the landing. On the other she listens to a visitor for one sample. Only the first can contradict a routine. The absence of an observation is not automatically an observation of absence.

The closed `regular` profile extends `curious`, not its camera. A trusted caller supplies a continuous discrete service stream. `Start` and `End` are inclusive samples on distinct ticks; zero or more `During` samples may intervene. Outside service only ordinary frames or testimony are valid. `Cancel` replaces a final sample with a gap. Reject malformed transitions, invalid identities and busy submissions before acceptance; retry the same tick. One arrival per sample; reject excess upstream, never hide overflow as an empty dock. The existing passenger bit remains a request, not an identity. A report and service sample cannot be submitted together; already pending speech can arrive during service.

Use pre-motion position. Coverage requires dock 0, on watch, visible water and no speech in an accepted exchange. A single missed sample permanently breaks negative coverage for that service. Positive evidence survives gaps, including cancellation. Publish once at completion, never while yielding. No sample replay. A completed service yields:

| Evidence for the tracked individual | Outcome | Routine support |
|---|---|---|
| Seen at least once, even at the close | Observed | add one, cap three |
| Tracked, uninterrupted coverage, never seen | Absent | subtract one, floor zero |
| Otherwise | Unknown | unchanged |

One firsthand identity slot. First visible arrival claims a vacant slot. A different person cannot displace a supported routine or an encounter already seen this service. At zero support a new visible identity may replace the old one, forgetting its question. Other arrivals are ignored, not mistaken for recognition. Same world and nonzero historical serial, never a handle or appearance. Validate arrivals against the caller’s continuing Objects issuer at acceptance. Retirement changes eligibility, not memory. Trusted replay must retain the corresponding world and issuer history; RIV3 does not reconstruct either or authorize untrusted records.

Two distinct positive services suffice for an expectation. On an absence with prior support at least two, retain the first unanswered closing tick. Repetition neither duplicates nor refreshes it. Seeing the person again does not explain an earlier absence. No automatic emotion, biography, destination, cause or conversation. These are bounded fixture settings, not universal psychology. The routine concerns attendance within service, not punctuality: a later arrival before close counts; repeated moves outside service erode support. Unknown mornings never count against it.

RIV3 is exactly 136 bytes. Bytes 0–103 are RIV2 except magic RIV3. Little-endian u64 serial at 104, most recent firsthand sighting tick at 112 and unanswered closing tick at 120 (zero means none). Byte 128 support; 129 open flags (1 open, 2 gap, 4 seen); 130 result (0 none or open, 1 Observed, 2 Absent, 3 Unknown); 131–135 zero. No open result, closed flags, future evidence or unsupported tags. Validate in scratch before replacement; reject pending, wrong size, version, world, profile or invalid state. Restore never replays evidence. No RIV1 or RIV2 migration. Private diagnostics only.

### Rewind the same dawn

Run `cargo run --locked -p legion-gameplay --example dock`. Two services teach Mira to expect one person. At the third, someone speaks. Does hearing the sound alone cost her the observation? No: change only whether she agreed to listen. The watched vacancy reduces support from two to one and opens a question at close. Listening makes it Unknown. Now slip the passenger through during that same exchange. The narrator checks all 136 bytes against the empty, distracted morning: identical. A later sighting restores support, not an explanation for yesterday. If the first two branches agree, check the accepted exchange and visibility at the middle sample, then compare byte 129 before closing.

### Dock verification

`river::regular()` and `regular_instance()` select Recognize Someone, Remember an Encounter, Learn a Routine, Notice an Absence, Wonder What Happened and Revise an Expectation. The closed compiler binds people/threshold/ceiling to 1/2/3. `regular` uses 17 input words; `curious` is the omission control for these facets. Four phases remain. A live arrival lookup scans at most N issuer slots at submission; the fixture uses two. The saved serial inherits the record world. Keep the issuer across replacement; structural checks cannot authenticate its history.

`make test` at 53c63bb content before the workspace bump, macOS arm64, rustc 1.100.0-nightly c656540d6: 224 B native owner (1 KiB limit), 136 B save (160 B target), 10,572 B Wasm probe (32 KiB limit). Case 14 median 1.901 ms for 108,000 ticks and 6,000 starts including fixture rosters (100 warmups, five batches, 100 ms budget). Not a comparison of identical workloads with the older profiles.

Cases 14–22 vary coverage, arrival, distraction, identity, closing time presence and cancellation. The one-phase schedule reads the view each tick; other schedules leave it sealed between submissions. Compare the entire record and ordered trace under six schedules: 1,818 boundaries per target and 11,970 cross-restores each way including the earlier voyages. Native stress: 180,000 ticks, 10,000 save cycles. Native symbols check selection; Wasm checks imports, exports and behavior. No board or browser measurement.
