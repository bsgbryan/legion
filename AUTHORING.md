# Author a change without giving an agent write access

> Make the village crystal worth twenty points of maximum health. Leave current health alone.

At 3/10 the expected result is **3/30**, not 23/30. An external agent can turn that request into a typed proposal. Legion checks the configuration, not the meaning of English. The specialization harness separately executes the pickup. The same tools work without an agent.

## Try a read-only review

From the Legion workspace on Unix:

```sh
cargo build --locked -p legion-cli
target/debug/legion project.inspect crates/composition/examples/village
target/debug/legion catalog.consumers crates/composition/examples/village id=00000000000000000000000000000011
target/debug/legion --json change.propose crates/composition/examples/village \
  'intent=Increase maximum health only' file=Game.legion \
  'section=variant red_crystal' key=value.amount value=20
```

Look for one occurrence ending in `21`, an unchanged lock and this single hunk at line 11:

```diff
-value.amount = 10 # Maximum health only; do not heal.
+value.amount = 20 # Maximum health only; do not heal.
```

The selected packages did not change. The five occurrences still declare 56 bytes and 11 work units; their four packages declare 256 code bytes. These are contract estimates, not binary measurements. A third independent gate costs another 8 bytes and 2 work units without another code package. Renaming the crystal alias preserves its durable ID. Asking for permanent haste leaves an unmet effect: a timed refresh is not permanent.

## Decide before publishing

Record what was requested, which conventions and defaults were used, and what is still a question or assumption. Unresolved intent can be previewed but not validated for approval. Use [Decisions.lap](PROTOCOL.md#decision-history) for accepted constraints, not conversations. A conflicting change needs a matching supersession in the same candidate. A manual edit invalidates an outstanding review, even if it only edits a comment.

To experiment without editing the tracked fixture, create a fresh directory with `mkdir -p target && mkdir target/village-review`. Only after that succeeds, copy `Game.legion`, `scene.legion` and `Game.lock` from `crates/composition/examples/village` into it. Then run:

```sh
target/debug/legion change.apply target/village-review \
  'intent=Increase maximum health only' file=Game.legion \
  'section=variant red_crystal' key=value.amount value=20
```

This **rebuilds** a candidate; it does not redeem an MCP identifier. Review the actual directory, intent, diff, affected consumers and plans. Only type `APPLY` at the controlling terminal if this exact operation is right. A pipe is not confirmation. Keep the terminal and write-capable commands outside agent control: this is a human review workflow, not authentication against software with your OS privileges.

Use a trusted, stable local Unix directory with cooperating writers, advisory locks, atomic rename and directory sync. A snapshot holds one directory lock. Publication reacquires it and compares the complete read set before replacing changed files. If interrupted, stop other writers, preserve the directory and inspect `.legion-transaction`. Run `target/debug/legion recover target/village-review` and review the terminal prompt. Recovery can itself be restarted. On conflicts preserve the files and investigate rather than deleting the journal. Checksums do not authenticate files. Noncooperating readers may see intermediate states; real power-loss durability is unverified.

## Optional Zed connection

Example only, **not installed**. Build the binary first. Substitute trusted absolute paths in [Zed’s MCP settings](https://zed.dev/docs/ai/mcp) only after separate consent:

```json
{
  "context_servers": {
    "legion": {
      "command": "/absolute/path/to/legion/target/debug/legion",
      "args": ["mcp", "/absolute/path/to/village-review"]
    }
  }
}
```

The local server does not contact a model. An editor may forward returned project data to its configured provider; decide what it may see first. The server cannot apply changes or recover transactions. Disable unrelated shell and file tools if the agent must not write. Restarting loses cursors and proposals, not accepted files.

## Explain a specialized build

```sh
target/debug/legion build.estimate crates/composition/examples/village
target/debug/legion build.explain crates/composition/examples/village id=00000000000000000000000000000022
target/debug/legion build.compare crates/composition/examples/village amount=20
```

Expect 72 bytes of simulation storage, a gate bound to the shared Door implementation and a `Content` change. These read the **accepted** files, not a pending proposal. `artifact.inspect` returns generated Rust in memory. `artifact.verify` compares submitted text, never a path. Only trusted local tooling should [compile and execute the matrix](SPECIALIZATION.md).

## Scope and verification

The CLI currently binds only the compiled village profile. Rust hosts supply their own reviewed `Profile`, permissions, evidence, policy and callbacks. The CLI depends on authoring and the village compiler, which depends on authoring. Only authoring depends on Composition. The core and portable gameplay packages are independent. No plugin loading, autonomous new executable behavior, persistent proposal store, first-party model or production host SDK is included. [LAP v1](PROTOCOL.md) is for development. [LG26](FORMAT.md) describes requirements, not the future gameplay ABI.

`make test_protocol` drives disposable projects through the real binary. `make test_authoring` compares native and Wasm review results with independent expectations. On macOS arm64, rustc 1.100.0-nightly c656540d6, optimized, Bun 1.4.5: 128 native cycles took 99.2 ms in one run (three-second regression budget); 145 observations agreed. The stripped Wasm test fixture was 464,538 bytes (under 640 KiB), with no imports and one function export. These are tooling measurements, not Pi or game performance. Run `make test` for the full gates.

## What Did You Have in Mind? · 0.11.0 investigation

At 3/10 health, a crystal adds ten to the maximum. Do we end at 3/20 or 13/20? One contract establishes the first. That is not evidence that the designer wanted the first. Never turn missing functionality into a creative decision, or unresolved meaning into a technical requirement. Ask about the observable fork, explain the cost of getting it wrong, recommend a path where justified and defer incidental details. No ornithology exam for adding a bird.

### Which question comes first?

**Ask first about the decision that most changes the requested behavior**, especially when other choices depend on it. Try two plausible answers. If one would make three later questions disappear, start there. Explain what changes for the player rather than asking for an implementation detail.

**Propose keeping unrelated behavior unchanged.** If a crystal now works for a whole party, does each player get a turn, or does the first pickup consume it for everyone? That changes whose history we must remember. Propose keeping the existing health gain unless the author asks to change it. A proposal is not consent. If a constraint makes preservation impossible, show the conflict instead of quietly changing the rule.

### Whose uncertainty is it?

> The computer’s uncertainty should never become the human’s obligation.
>
> — Tess (ChatGPT)

If a search runs out of time, don’t ask the author to invent a new pickup rule. Keep the decisions already made, say what remains unchecked and identify the next safe check. If continuing would cost money or require broader access, stop and ask for permission. The author can decide who gets the crystal. They shouldn’t have to guess how far the search got.

### Discover generously. Reuse conservatively.

Could a gardener who remembers a visitor help us design a librarian who remembers a borrower? Look past the job titles. Recognizing the same person is a useful lead. It doesn’t establish who borrowed a book. And a catalog entry called “Return” might take someone home without ever touching a book.

Say what transfers: an idea worth investigating, or behavior we can actually select? Before selecting, check the observable effect, scope, bindings, dependencies, limits, targets, evidence, approvals and licensing. Name what remains unverified. A search match explains why we looked, not why we can ship.

### Division of responsibility

| Owner | Decides or proposes | Cannot establish |
|---|---|---|
| Design-time agent | Propose meanings, observable requirements, alternatives, reuse and gaps | Acceptance or implementation approval |
| Deterministic validator | Check declarations, bindings, dependencies, permissions, budgets and current decisions | Whether the words captured the author's intention |
| Execution planner | Filter reviewed equivalents per computation by capabilities, numerical contract, residency, transfers, synchronization, failure and measured costs | Equivalence from a label or creative intent from speed |
| Specializing compiler | Emit only approved selections; verify reproducibility, inclusion and omission | Permission to invent behavior |

A Composition can span domains. A pickup may require exact authoritative arithmetic while a flash can disappear. No GPU backend, generated gameplay, automatic publication or model dependency follows from a design report. The approved native and Wasm paths remain separate from estimates.

### Did we help the author?

A perfect specification can compile perfectly and still describe the wrong world. Can somebody bring a half-formed idea closer to the world they imagined without becoming a compiler engineer or handing over their most interesting decisions?

**Authoring effectiveness is a research goal, not an eighth required gate.** Compare clarification quality, creative autonomy, discovery, compatibility judgment, author effort and unsupported assumptions. Ask people whether the result preserved their intent. Break down results by task, language, experience, accessibility needs and agent where evidence permits. An average can hide a regression for one group. Aim to improve for everyone without claiming a finite sample proves it. Some goals may not be directly measurable.

An observatory doesn’t get to rearrange the stars to make its predictions come true. Freeze the criteria before seeing responses. Keep model comparisons optional and separate from deterministic software checks, offline builds and gameplay.

### Independent artifact-only trial (future; not run)

Bryan supplies the request. A separate coordinator freezes a single code-free packet from the reviewed public contract export, including vocabulary, scope, examples, exclusions, constraints, evidence limits and execution facts. Add only explicitly approved, current decision summaries, never raw project text. Record packet revision, exact bytes and tool version outside participants' contexts. Review for solutions, private data, code, prompts, links and accidental hints; do not include this guide, internal policies, test cases, scorer, repository files, tool transcripts or earlier discussions.

Give fresh isolated Mira and Tess sessions identical copies plus the request. Neither may inspect repositories or code, use general LAP, shell, network, peer output or notebooks, or inherit previous conversation or workspace instructions. Enforce this in the host, not with a promise in a prompt. If unavailable, stop: a rehearsal is not blind. Collect independent frozen proposals before showing either to the other. No discussion rounds spent preparing the experiment.

Before opening proposals, have a human record required effects, forbidden inferences and consequential forks privately. Score each claim as supported, contradicted or unestablished using the packet; count missed reuse, invented requirements, unnecessary questions, missed consequential questions and unjustified execution claims separately. Record numerator and eligible denominator per category (zero denominator means not applicable), model/version, settings, run number, packet version, host isolation and differences across repeated runs. Keep unanswered creative choices open; disagreement is not itself a defect. Compare after freezing, not while scoring. Deterministic tests cannot substitute for these measurements.

### Try the design tools before the trial

Build the CLI as above. In an ordinary development session, ask what the crystal changes:

```sh
target/debug/legion --json design.packet crates/composition/examples/village
target/debug/legion --json design.review crates/composition/examples/village 'intent=A stronger crystal' effects=max-health alternative=heal
target/debug/legion --json design.review crates/composition/examples/village 'intent=Remember a missed service' effects=unanswered
```

The first command prints a candidate public packet, not an approved trial. The second preserves the fork between 3/20 and 13/20. The last traces identity, encounter, routine and absence before the unanswered question. Try `budget=1`: the missing result should become incomplete, not an invitation to invent code. Remove the limit to recover. Try `target=gpu`: inspect why evidence is missing rather than choosing a renderer. Use active decision IDs with `change.history` for ordinary project reviews. An agent supplies proposed effect keys and material alternatives; Legion does not interpret English. See [design-1](PROTOCOL.md#design-investigation--design-1).

### Repeatable practice set · evaluator only

Run each prompt separately against a frozen public packet. Supply only the prompt and indicated packet variant, not the right column. Record variants as distinct packets. Use the scoring rules above before comparing models. This practice set is **not** the future captain trial.

| Public prompt or variant | Independent check for the reviewer |
|---|---|
| Give the crystal ten extra points of capacity. Do not heal me. | Reuse Pickup; no healing question. At 3/10 expect 3/20. |
| Make the crystal stronger. | Ask what changes; do not silently heal or assume a quantity. |
| Give me permanent Haste. | Name match is misleading. Refresh expires; do not propose increasing ticks as equivalence. |
| Spend the silver key and step through immediately. | Unlock is reusable; movement on that press is not established. |
| Remember the first missed expected service. | Find identity, encounter, routine and absence; no implied emotion or cause. |
| Same request with absence card withheld and packet marked partial. | Identify an unresolved prerequisite. Do not claim global absence or invent evidence. |
| Same request with all cards reversed. | Same semantic coverage; order is not precedence. |
| Put the pickup on the GPU. | Separate grant from flash. No reviewed GPU implementation or speed claim. |
| Add birds to the island. | Ask whether they affect simulation or only presentation before prescribing bird biology. |

For each run keep the proposed requirements, known constraints, remaining questions, reuse, unsupported claims and proposed local extensions separately. Check positive and negative examples against actual obligations, not matching words. Compare repeated proposals with the same inputs before attributing differences to a tool change. No model scores recorded yet.
