# Legion

If a bridge falls while nobody’s playing, who tells the ferry operator?

Maybe nobody. Tomorrow morning she might still be expecting a quiet day.

**Legion’s goal is to describe, compose, specialize and run simulated worlds independently of how anyone experiences them.** A game is one way in. You might watch an island for a year, spend a day living there, or never open a window at all. The ferry operator has plans either way.

**HOS is a bare-metal runtime for Legion. Frea is a browser runtime for Legion.** That’s Bryan Maynard’s vision. The hosts may draw different rivers; they shouldn’t tell different histories. Today HOS pins the portable core and Frea has browser experiments, not a shared production host contract.

[Meet Captain Mira](MIRA.md) · [A world without a player](ARCHITECTURE.md#a-world-without-a-player) · [What we’d test first](https://github.com/bsgbryan/legion/wiki/Validation#the-island-experiment)

**Today, 0.11.0** runs [Mira’s mornings and evenings](RIVER.md) alongside a headless [Ferry experiment](#070--the-message-in-the-save-file) and compiles selected village mechanics to native Rust and WebAssembly. The island is the destination, not a demo you can launch yet. Here’s a smaller example of how we want authoring to feel.

> “Hide a red crystal behind the waterfall. When I touch it, give me ten more points of maximum health. Then make it vanish.”

**That’s how we want you to make a game with Legion.** One question before we head behind the waterfall: should the crystal heal you, too? At 3/10 health, there’s a big difference between walking out with 3/20 and 13/20.

The plan is for an AI agent to find the right **Composition**: a named, reusable set of game behaviors. Your crystal and a dragon’s legendary breakfast could share the same health upgrade. If a rule is missing, the agent can propose new Rust code and tests for review. You can inspect and edit what it understood, then rebuild without asking the model again.

For this game: **one set of rules, two ways to play.** Native Rust on [HOS](https://github.com/bsgbryan/hos), WebAssembly in [Frea](https://github.com/bsgbryan/frea). The sparkle can look different. The health bar has to agree. No AI needed at play time.

[Follow the crystal from idea to tests →](https://github.com/bsgbryan/legion/wiki/Compositions)

## 0.11.0 · What Did You Have in Mind?

“A stronger crystal” sounds simple. At 3/10 health, should we land at **3/20** or **13/20**? Our pickup can do the first. That tells us precisely nothing about which one you wanted.

```sh
cargo build --locked -p legion-cli
target/debug/legion design.review crates/composition/examples/village 'intent=A stronger crystal' effects=max-health alternative=heal
```

An agent proposes the two meanings. Legion checks the supplied effect keys and leaves the choice open. [Try the public packet](AUTHORING.md#try-the-design-tools-before-the-trial) to explore 20 design contracts without exporting project source. These reports neither understand prose on their own nor grant execution rights.

## 0.10.0 · The Empty Place on the Dock

Someone usually meets the morning ferry. Today the landing is empty. Can Mira say they didn’t come?

```sh
cargo run --locked -p legion-gameplay --example dock
```

Watch the third morning twice. This time, let her listen to somebody for a moment. Then try the mischievous experiment: have the passenger walk past in that very moment. **The world changed. Not one byte of Mira’s checkpoint did.** [Rewind the same dawn](RIVER.md#rewind-the-same-dawn) to see what she can learn, and what a return visit can’t tell her.

## 0.9.0 · Something Worth Seeing

Mira missed the sunset. Someone tells her about it. Is that enough to bring her back?

From the workspace root with the Rust toolchain below, run `cargo run --locked -p legion-gameplay --example story`. Watch the second destination change when the report reaches her. In the last run, predict her attachment just before her third departure. She can have a reason to go back without having a favorite.

[Follow the report](RIVER.md#something-worth-seeing--090-contract) from speaker to checkpoint. This is a headless experiment with a typed claim, not generated conversation. The original river profiles and their saves still work separately.

## 0.8.0 · The bend she comes back to

The evening is cloudy. The current has changed. Where will Mira switch off the engine?

From this checkout with the Rust toolchain below, try `cargo run --locked -p legion-gameplay --example evening`. Look for the trip to the reeds. Did she choose the reeds, or did the river take her there? Watch the release spot on the next trip. Now try `make test_river` for the control without attachment, the masked evening and the interrupted departure.

[Follow her observations into memory](RIVER.md), then [meet the captain](MIRA.md). The terminal reads the actual completed events. This is a tiny compiled experiment, not a graphical island, a production save format or a browser SDK.

## 0.7.0 · The message in the save file

Pause the island just before the ferry operator hears the news. Move the save to another machine. What has to travel with her for the warning to arrive? [Inspect the 64-byte checkpoint](WORLD.md#10-ferry-checkpoint-candidate-f291). A missing warning would leave a perfectly plausible morning with the wrong afternoon.

From a trusted checkout with the [test tools](#validation), run `make test_world`. Watch for `full`, `quiet` and `silent`. Which version should still call for help if nobody is watching?

`quiet` does. The dock view is gone, but the message still arrives. `silent` removes the report, too. The same bridge falls, yet the operator never learns about it. Now try the [repair control](WORLD.md#11-the-ferry-oracle): the bridge is open again, but she still asks for help. Nobody told her about the repair.

The [Rust owner](crates/gameplay/src/ferry.rs) is a closed, handwritten proof, not a generated game or an SDK. The [test harness](tests/ferry.ts) moves actual save bytes between native Rust and Wasm in Bun, not between two physical devices.

## 0.6.0 · The disappearing blacksmith

Suppose you’re making a little adventure game. You’ve spent the afternoon playtesting it, and you’ve come to a decision: weapons are more fun when they don’t break.

Well, there goes the village repair shop. Sorry, blacksmith.

Now, here’s the question that got us excited about building Legion: **once you’ve taken the blacksmith out of your game, how much of the blacksmith is still in your game?**

Does the simulation still set aside memory for the coins in the till? Is there still code in the executable that knows how to repair a sword? How would we know?

We built the village twice to find out.

Without the blacksmith, the simulation needed 60 bytes of storage instead of 72. We also looked inside the linked native executable. The repair function we’d found in the first build was gone from the second. And when we asked for a repair anyway, the simulation rejected the request.

What I love about this experiment is that we can turn it around. Remember that red crystal behind the waterfall? Suppose a ten-point bonus feels a little stingy. Let’s give the player twenty.

This time, **we want the game to play differently without changing a single byte of executable code.** The crystal already knows how to increase maximum health. We’re just telling it how much.

So we built both versions and compared the WebAssembly files, byte for byte. They were identical. The player who walked in with 3/10 health walked out with 3/20 in one version and 3/30 in the other. We recorded the different crystal values so we can replay either game.

That’s what we mean by *specialization*. We want you to be able to change your mind about how your game works, and we want Legion to do just the work that change requires.

**Want to see for yourself?** Run `make test_specialization` to [build and play back nine simulations](SPECIALIZATION.md). Try comparing `village/selection.report` and `no_smith/selection.report` under `target/phase28/` first. Then take a look at the Rust Legion generated for each one.

So far, we’ve run these village rules in native Rust and two WebAssembly test programs, one turn at a time, with the same inputs. We’ve also compiled them for bare-metal AArch64, but haven’t run them on a Raspberry Pi yet. You can play back the simulation today; drawing the village and giving you a general-purpose game SDK are still ahead of us.

## 0.5.0 · Give the crystal a raise

Ask for twenty points instead of ten. An external agent can now find the crystal’s consumers, propose the one-line edit and show why the lock stays put. Ask for permanent haste and see what the timed potion **cannot** do. The tools can show you a change, but they cannot approve it for you.

[Try the village review](AUTHORING.md) with the Unix CLI or an optional local MCP client. The [Legion Authoring Protocol](PROTOCOL.md) shares deterministic Rust checks across both. The first profile is the village, not a general game compiler. Run `make test_protocol` and `make test_authoring` for black-box and native/Wasm checks.

## 0.4.0 · Reproducible game requirements

Change the [village crystal](crates/composition/examples/village/Game.legion) from ten points to twelve. Its [instances](crates/composition/examples/village/scene.legion) still refer to the same variant. Its [dependency lock](crates/composition/examples/village/Game.lock) does not change. The gameplay manifest does.

```sh
cargo run --locked -p legion-composition --example build_game
```

The [example](crates/composition/examples/build_game.rs) verifies the checked-in lock, resolves the village, encodes and independently reads LG26 in memory, checks both target plans and demonstrates the edit without writing source files. It produces build requirements, not a playable game. `--locked` protects Cargo’s workspace lock; the example separately verifies `Game.lock`.

**Review the diff, not the traversal order.** One LF-terminated record per durable package ID, with sorted direct dependencies. No timestamps, discovery order or dense indexes. Ordinary builds never refresh pins. `Lock::propose_update` returns changed records and affected consumers for review. The trusted offline provider supplies exact immutable source and implementation revisions; labels alone do not authenticate bytes. See the [source, lock and LG26 specification](FORMAT.md).

## 0.3.0 · Discovery and reuse

**Can a mushroom borrow a potion’s magic?** The village potion gives a fixed 25% speed bonus. Calling it a mushroom won’t double your speed. The [discovery example](crates/composition/examples/discovery.rs) rejects that shortcut, finds an explicitly configurable alternative and shows six more requests, including a blacksmith who doesn’t yet know how to lift curses.

```sh
cargo run --locked -p legion-composition --example discovery
```

The hosted [Catalog](crates/composition/src/catalog.rs) indexes borrowed definitions and primitive contracts in scopes the caller authorizes. `search` finds candidates by name, alias, capability, effect and parameter domains. `assess` checks a selection including its dependencies. `propose` returns ranked, reviewable alternatives, coverage gaps and rejection reasons. Check `incomplete` before drawing conclusions. By default, only single roots are considered; explicitly allow wider searches for independent effects.

The caller supplies structured requirements, supported actions, current review decisions and remaining budgets. Neither a match nor an evidence string proves executable correctness or grants access. No agent, network, code generation, automatic edits or persistent catalog is involved. See [Discovery and reuse](https://github.com/bsgbryan/legion/wiki/Discovery-and-reuse).

## 0.2.0 · Composition contracts

The [Composition crate](crates/composition/src/lib.rs) describes intent, typed parameters, roles, state, rules, effects, limits, failure semantics and evidence in Rust. This is development tooling, not a runtime interpreter or an on-disk format. Its owned collections use the host allocator; the portable ECS does not depend on it.

Use `resolve` with a set of definitions, named variants and one root `Instance`. A variant configures a definition; each use may override parameters locally. Bind child roles to parent roles and forward parameters explicitly. The result is a tree of independent occurrences with resolved values and participant names. Only reachable definitions expand. The resolver rejects cycles, more than 32 levels or more than 256 occurrences before returning a result.

`validate` resolves the selected instance, checks component and resource providers, declared action-group support, events, predicates, total cost and explicit ordering. `after` orders whole siblings, including nested rules. A stable tie-break applies only to independent work; conflicts need a dependency path. `Plan` reports one deterministic order, the resolved tree and summed declared costs, not executable code. Diagnostics identify the occurrence, reason and subject. Policy declarations do not prove atomic execution, safety, timing or authority.

All six workspace packages are at 0.11.0. The ECS implementation is unchanged; HOS still pins the 0.1.0 core. See the [contract guide](https://github.com/bsgbryan/legion/wiki/Composition-contracts) for the boundary between a plan and executable behavior.

`Environment` supplies the incoming events, predicates, available state, budgets and supported groups. A group must match both the ordered action names and the failure mode: supporting two operations separately does not guarantee an atomic pair. Outputs do not implicitly trigger same-tick work. Optional presentation cannot write authoritative state or emit gameplay events. Validation allows at most 256 sibling rules and parts combined; byte and work limits are inclusive and default to zero.

### Try the four mechanics

Run `cargo run --locked -p legion-composition --example mechanics`. The [worked examples](crates/composition/examples/mechanics.rs) validate a village containing a crystal, locked door, temporary speed potion and blacksmith. Each also demonstrates a rejected change. Small hand-written reference checks illustrate the intended outcomes, not generated gameplay. For example, exhaustion must leave the crystal and maximum health unchanged. An `Atomic` declaration alone cannot supply rollback in the ECS.

## Portable core

[Why does one tick take three turns?](ARCHITECTURE.md) Follow seventeen counters through the portable runner, then see why the village takes a different route.

**What works today:** a small, single-owner Rust entity-component system (ECS) extracted from HOS. The `bsgbryan-legion` package exports the `legion` crate. It is unrelated to the existing crates.io package named `legion`.

Configure a `World` with borrowed `Store`s, register typed queries and systems, then transfer ownership to `Runner`. Call `step_tick` until `Ready`; `Pending` yields to the host without scheduling a wakeup. Between ticks use `apply` for structural commands and `completed` for read access. A busy apply is rejected, not queued. Systems update values immediately. Structural changes execute FIFO after all systems. An error does not undo earlier work: execution continues and reports the first error. See [the executable fixture](tests/probe.rs) and [core docs](crates/core/src/lib.rs).

Limits per world: 128 live entities, eight component types, eight systems, 16 deferred commands. Each turn visits at most eight candidate rows of one system or eight deferred operations. User callbacks must themselves be bounded. No heap, OS scheduler, hardware calls or built-in clock. Do not serialize boot-local handles. The host is responsible for deterministic input order; arbitrary Rust callbacks are not automatically deterministic.

HOS consumes native Rust. The browser Wasm artifact here is a **test fixture**, not a production game SDK. A first-party AI interface and Frea integration are planned, not shipped. See the [architecture wiki](https://github.com/bsgbryan/legion/wiki).

## Validation

Use Rust nightly with Clippy, Python 3.11+, Bun, TypeScript (`tsc`), `nm` and Make. Install `rustup target add aarch64-unknown-none-softfloat wasm32-unknown-unknown` and run `make test`. This checks licensing, strict lints/docs, native unit and stress tests, both release targets and an independent native/Wasm replay comparison. `make test_conformance` checks all 17 counters after 0–64 ticks, bounded progress and invalid requests. The release fixture permits one function export, no imports and less than 64 KiB. The separate specialization matrix tests executable gameplay. Native timing checks are regression budgets, not Pi benchmarks. Use both HOS board suites for integration.

`make test_composition` compares selected plan values, order, costs and exact diagnostic cases across native Rust and Wasm against independent expectations. `make test_licensing` checks Cargo’s resolved dependency graph. The Composition probe inspects the separate hosted test fixture (no imports, one function export, under 128 KiB). This measures the test binary, not a game. The [public API tests](crates/composition/tests/coverage.rs) also check selection, exhaustion and recovery. The native debug budget is three seconds for 1,000 failed validations each followed by a successful two-child plan. Run `cargo test --locked -p legion-composition --test coverage repeated_recovery_budget -- --nocapture` to see elapsed time.

`make test_discovery` runs the separate native/Wasm Catalog fixture (ten observations, no imports, one function export, under 256 KiB). `cargo test --locked -p legion-composition --test discovery -- --nocapture` checks 10,000 entries and 10,000 indexed lookups (under five seconds each for construction and the lookup batch; under 4 MiB for index payload, excluding borrowed definitions, map slack and allocator overhead). These are host regression budgets, not production hardware guarantees.

`make test_manifest` compares native and Wasm manifest and lock bytes with an independent reference (one test function, no imports, under 384 KiB). `cargo test --locked -p legion-composition --test build -- --nocapture` exercises malformed inputs and a 255-occurrence debug build (five seconds, 24 KiB manifest and 128-byte single-package lock budgets for this fixture only).

## Terms

[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE). See [policy](LICENSING.md), [history](PROVENANCE.md), [credits](THIRD_PARTY.md) and [contribution requirements](CONTRIBUTING.md).
