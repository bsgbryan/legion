# Legion

> “Hide a red crystal behind the waterfall. When I touch it, give me ten more points of maximum health. Then make it vanish.”

**That’s how we want you to make a game with Legion.** One question before we head behind the waterfall: should the crystal heal you, too? At 3/10 health, there’s a big difference between walking out with 3/20 and 13/20.

The plan is for an AI agent to find the right **Composition**: a named, reusable set of game behaviors. Your crystal and a dragon’s legendary breakfast could share the same health upgrade. If a rule is missing, the agent can propose new Rust code and tests for review. You can inspect and edit what it understood, then rebuild without asking the model again.

The goal: **one set of game rules, two ways to play.** Native Rust on [HOS](https://github.com/bsgbryan/hos), WebAssembly in [Frea](https://github.com/bsgbryan/frea). The sparkle can look different. The health bar has to agree. No AI needed at play time.

[Follow the crystal from idea to tests →](https://github.com/bsgbryan/legion/wiki/Compositions)

## 0.2.0 · Composition contracts

The [Composition crate](crates/composition/src/lib.rs) describes intent, typed parameters, roles, state, rules, effects, limits, failure semantics and evidence in Rust. This is development tooling, not a runtime interpreter or an on-disk format. Its owned collections use the host allocator; the portable ECS does not depend on it.

Use `resolve` with a set of definitions, named variants and one root `Instance`. A variant configures a definition; each use may override parameters locally. Bind child roles to parent roles and forward parameters explicitly. The result is a tree of independent occurrences with resolved values and participant names. Only reachable definitions expand. The resolver rejects cycles, more than 32 levels or more than 256 occurrences before returning a result.

`validate` resolves the selected instance, checks component and resource providers, declared action-group support, events, predicates, total cost and explicit ordering. `after` orders whole siblings, including nested rules. A stable tie-break applies only to independent work; conflicts need a dependency path. `Plan` reports one deterministic order, the resolved tree and summed declared costs, not executable code. Diagnostics identify the occurrence, reason and subject. Policy declarations do not prove atomic execution, safety, timing or authority.

Both workspace packages are at 0.2.0. The ECS implementation is unchanged; HOS still pins the 0.1.0 core. See the [contract guide](https://github.com/bsgbryan/legion/wiki/Composition-contracts) for the boundary between a plan and executable behavior.

`Environment` supplies the incoming events, predicates, available state, budgets and supported groups. A group must match both the ordered action names and the failure mode: supporting two operations separately does not guarantee an atomic pair. Outputs do not implicitly trigger same-tick work. Optional presentation cannot write authoritative state or emit gameplay events. Validation allows at most 256 sibling rules and parts combined; byte and work limits are inclusive and default to zero.

### Try the four mechanics

Run `cargo run --locked -p legion-composition --example mechanics`. The [worked examples](crates/composition/examples/mechanics.rs) validate a village containing a crystal, locked door, temporary speed potion and blacksmith. Each also demonstrates a rejected change. Small hand-written reference checks illustrate the intended outcomes, not generated gameplay. For example, exhaustion must leave the crystal and maximum health unchanged. An `Atomic` declaration alone cannot supply rollback in the ECS.

## Portable core

**What works today:** a small, single-owner Rust entity-component system (ECS) extracted from HOS. The `bsgbryan-legion` package exports the `legion` crate. It is unrelated to the existing crates.io package named `legion`.

Configure a `World` with borrowed `Store`s, register typed queries and systems, then transfer ownership to `Runner`. Call `step_tick` until `Ready`; `Pending` yields to the host without scheduling a wakeup. Between ticks use `apply` for structural commands and `completed` for read access. A busy apply is rejected, not queued. Systems update values immediately. Structural changes execute FIFO after all systems. An error does not undo earlier work: execution continues and reports the first error. See [the executable fixture](tests/probe.rs) and [core docs](crates/core/src/lib.rs).

Limits per world: 128 live entities, eight component types, eight systems, 16 deferred commands. Each turn visits at most eight candidate rows of one system or eight deferred operations. User callbacks must themselves be bounded. No heap, OS scheduler, hardware calls or built-in clock. Do not serialize boot-local handles. The host is responsible for deterministic input order; arbitrary Rust callbacks are not automatically deterministic.

HOS consumes native Rust. The browser Wasm artifact here is a **test fixture**, not a production game SDK. AI authoring, the catalog, manifest, specialized compiler and Frea integration are planned, not shipped. See the [architecture wiki](https://github.com/bsgbryan/legion/wiki).

## Validation

Use Rust nightly with Clippy, Python 3.11+, Bun and Make. Install `rustup target add aarch64-unknown-none-softfloat wasm32-unknown-unknown` and run `make test`. This checks licensing, strict lints/docs, native unit and stress tests, both release targets and an independent native/Wasm replay comparison. `make test_conformance` checks all 17 counters after 0–64 ticks, bounded progress and invalid requests. The release fixture permits one function export, no imports and less than 64 KiB. These are artifact checks, not a claim of a functioning game compiler. Native timing checks are regression budgets, not Pi benchmarks. Use both HOS board suites for integration.

`make test_composition` compares selected plan values, order, costs and exact diagnostic cases across native Rust and Wasm against independent expectations. `make test_licensing` checks Cargo’s resolved dependency graph. The Composition probe inspects the separate hosted test fixture (no imports, one function export, under 128 KiB). This measures the test binary, not a game. The [public API tests](crates/composition/tests/coverage.rs) also check selection, exhaustion and recovery. The native debug budget is three seconds for 1,000 failed validations each followed by a successful two-child plan. Run `cargo test --locked -p legion-composition --test coverage repeated_recovery_budget -- --nocapture` to see elapsed time.

## Terms

[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE). See [policy](LICENSING.md), [history](PROVENANCE.md), [credits](THIRD_PARTY.md) and [contribution requirements](CONTRIBUTING.md).
