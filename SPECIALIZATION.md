# Legion 0.6.0 · Compile the village

Run `make test_specialization` from a trusted Legion checkout with Rust nightly, Clippy, the `wasm32-unknown-unknown` and `aarch64-unknown-none-softfloat` targets, Python 3.11+, `nm`, Bun and Make. Use the default local Cargo target directory. This command **compiles and executes Rust**. Use a trusted build tree, not an untrusted cache or a project supplied by an agent. No model calls, plugins or downloads are required with the toolchains installed.

## What is selected?

`legion-compiler` uses the [authoring profile](AUTHORING.md) to rebuild the supplied files, including current decisions and trusted facts for both targets. `Plan::checked` compares incoming [LG26](FORMAT.md) bytes to that accepted game. `Plan::build` derives the bytes itself. Only the built-in village is supported. A valid manifest, public `Game`, package name or LAP response is not executable approval.

The closed registry checks exact IDs, source and implementation revisions and empty dependency lists. The trusted toolchain and checkout supply the Rust corresponding to those labels; they do not authenticate themselves. Reject unsupported role pairs, repeated slots, unregistered implementations and rule paths that differ from the checked schedule. Occurrences run in durable ID order with explicit internal ordering. The first backend supports a single gem, up to three matching player/gate pairs, one haste effect and one shop. It does not lower arbitrary nested contracts. Only the compiler's own identifiers, fixed templates and validated numbers enter generated Rust.

The four implementations are independent `no_std` Rust in `legion-gameplay`. The generated `Simulation` is a static layout for known participants. It does not allocate a generic `World`, scan dynamic ECS queries or link the hosted compiler. The existing ECS and `Runner` remain unchanged. No allocator, implicit clock or OS service is required by the simulation. The separate stateful Wasm **test wrapper** uses Rust thread-local storage and links no host imports.

## Run one tick

`Simulation::new(amount)` initializes a new session. With the crystal selected, pass the accepted amount (1–100); other plans ignore it. Range checking is not replay authentication. Pin the accepted manifest, content, implementation/tool revisions and ordered input together. There is no hot swap or save loader. `submit(input)` rejects unknown bits, an active tick or tick overflow without advancing time. `step()` runs at most one rule and returns true at completion or when idle. No reads or additional input are accepted during a tick. `read(index)` returns completed values only; it is a fixture view, not a stable wire format. The host supplies pacing according to the accepted tick rate.

| Input bit value | Meaning | Successful event IDs |
|---:|---|---|
| 1 | Contact crystal | 1 collected; 2 optional sparkle |
| 2, 4, 8 | Interact with gate 1, 2, 3 | 3, 4, 8 respectively |
| 16 | Drink after checking expiry on every tick | 5 expired, 6 refreshed |
| 32, 64 | Request repair, shop is open | 7 paid and repaired |
| 128, 256 | Test missing collection capacity or failed presentation | No extra event |

Each selected rule can emit at most one event. Eight fixed four-bit slots suffice, lowest first. No dynamic queue reservation is required. Exclusive, checked writes are prepared before commit; an unsuccessful operation does not roll back independent rules. A failed sparkle cannot undo a grant. The save flag lasts for this simulation, not across restarts. Each door spends one key without movement. Haste adds `floor(base / 4)` until an exclusive checked deadline; refreshing cannot stack. Repair transfers one coin for ten durability capped at 100. The village uses fixture initial values (3/10 health, one key per gate, two buyer coins, empty till, 70 durability). Overflow rejects the affected transition.

Read indices 0–12: tick, current health, maximum, present, saved, keys/lock for player 1 then player 2, haste deadline, buyer gold, till, durability. Indices 13–15: event count, packed events and scheduled pending turns. Indices 16–17: third keys/lock if present. Omitted fields read zero. The Wasm wrapper exports `reset`, `submit`, `step`, `read`; failed or busy reset does not replace the simulation. Its unavailable sentinel `u32::MAX` can coincide with real data, so use the completion result. It is not the production Frea ABI.

## Inspect the outputs

The trusted [example](crates/compiler/examples/specialize.rs) generates `target/phase28/{empty,crystal,door,two_doors,potion,smith,village,no_smith,rebalanced}/`. Empty is a measurement control, not a valid empty game. Subsets explicitly derive their own fixture locks in memory. Ordinary authoring never refreshes a lock. Each directory has `simulation.rs`, `selection.report`, `memory.report`, `content.txt` and (except empty) `requirements.lg26`. Unchanged generated files are not rewritten. The reports are for review, not versioned inputs.

The [build harness](tests/specialization.py) checks generated source references and unstripped native text symbols with a negative control. It retains native and AArch64 simulation archives, matching gameplay libraries where needed, `native_probe`, `native.txt`, indexed `sim.wasm` and stateful `host.wasm`. The library inputs can contain unselected definitions; selection evidence concerns the generated calls and linked programs, not wholesale shipping of archives. The indexed probe replays a fixed input prefix per observation; use `step` for incremental simulation. The [independent oracle](tests/specialization.ts) checks both Wasm interfaces, imports, signatures, negative controls, replay, failures and byte identity. Names or sizes alone cannot establish absence of arbitrary machine code.

## Regression evidence

Local example: macOS arm64, rustc 1.100.0-nightly c656540d6, optimized single codegen unit, panic abort and fat LTO at final link, Bun 1.4.5. In one run the complete village measured 16,586 bytes for stateful Wasm vs 16,325 without the smith. One and two gates measured 15,609 and 15,705. Changing only the crystal from 10 to 20 produced different requirements but identical generated Rust and both Wasm binaries. Haste duration is structural. Both host classifications must agree before content reuse.

The full village has 52 bytes of state including tick, plus 16 bytes for input, cursor and events and four for the amount. Actual `repr(C)` size and alignment are asserted at compile time. This is distinct from the contract's 56 declared bytes and 256 declared code bytes. Neither includes call stack, archives, wrappers or host memory.

Each of nine cases checks 1,003 ticks × 16 logical words per executing target. Budgets: under 64 KiB per Wasm fixture, at most 2 MiB for the native executable and 512 KiB for the bare-metal simulation archive. Under one second for 100,000 native idle-input ticks and at most one second per stateful Wasm loop including assertions and pauses. A debug run of 128 compiler rejection/rebuild pairs took 266 ms (five-second budget). Timings are regression checks, not gameplay frame rates. AArch64 is compile-only. No board, browser, HOS or Frea integration is claimed.
