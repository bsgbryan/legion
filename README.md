# Legion

A small, single-owner Rust ECS extracted from [HOS](https://github.com/bsgbryan/hos). The `bsgbryan-legion` package exports the `legion` crate. It is unrelated to the existing crates.io package named `legion`.

## 0.1.0 · Portable core

Configure a `World` with borrowed `Store`s, register typed queries and systems, then transfer ownership to `Runner`. Call `step_tick` until `Ready`; `Pending` yields to the host without scheduling a wakeup. Between ticks use `apply` for structural commands and `completed` for read access. A busy apply is rejected, not queued. Systems update values immediately. Structural changes execute FIFO after all systems. An error does not undo earlier work: execution continues and reports the first error. See [the executable fixture](tests/probe.rs) and [core docs](crates/core/src/lib.rs).

Limits per world: 128 live entities, eight component types, eight systems, 16 deferred commands. Each turn visits at most eight candidate rows of one system or eight deferred operations. User callbacks must themselves be bounded. No heap, OS scheduler, hardware calls or built-in clock. Do not serialize boot-local handles. The host is responsible for deterministic input order; arbitrary Rust callbacks are not automatically deterministic.

HOS consumes native Rust. The browser Wasm artifact here is a **test fixture**, not a production game SDK. Frea integration and ahead-of-time specialization are future phases; catalog and manifest design awaits consultation. See the [architecture wiki](https://github.com/bsgbryan/legion/wiki).

## Validation

Use Rust nightly with Clippy, Python 3.11+, Bun and Make. Install `rustup target add aarch64-unknown-none-softfloat wasm32-unknown-unknown` and run `make test`. This checks licensing, strict lints/docs, native unit and stress tests, both release targets and an independent native/Wasm replay comparison. `make test_conformance` checks all 17 counters after 0–64 ticks, bounded progress and invalid requests. The release fixture permits one function export, no imports and less than 64 KiB. These are artifact checks, not a claim of a functioning game compiler. Native timing checks are regression budgets, not Pi benchmarks. Use both HOS board suites for integration.

## Terms

[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE). See [policy](LICENSING.md), [history](PROVENANCE.md), [credits](THIRD_PARTY.md) and [contribution requirements](CONTRIBUTING.md).
