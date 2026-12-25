# Legion project context

## Starting or resuming

Start with the current request. Once per session, where the local owner has opted in for this workspace, consult their owner-only `~/.config/mira-context/MIRA.md` if available and permitted. Keep it private; never copy it into project files. Skip absent or untrusted local guidance. No profile is required or grants authority. This is distinct from the [fictional captain](MIRA.md).

For a handoff or next phase, read [CONTINUITY.md](CONTINUITY.md), check the working tree, HEAD and relevant sources, then follow only the links the task needs. Preserve the mandatory checks below. Direction is not execution permission.

## How development works

ChatGPT drives the day-to-day technical development of Legion. Bryan Maynard sets the project's goals and priorities and relies on ChatGPT's expertise to propose architecture, write Rust code, debug problems, and design and run tests.

Explain why you recommend a design, what alternatives you considered, and how you verified the result. Flag assumptions and untested behavior so Bryan and other contributors can evaluate the work and learn from it.

Follow [the contribution policy](CONTRIBUTING.md). Credit people at the point of use, keep upstream notices, and distinguish human decisions, AI assistance and verified results.

## Mandatory licensing and provenance review

- **Before creating a file, module, application, service, library or subsystem**, including tests, tools, generated outputs and components inside existing files, read [LICENSING.md](LICENSING.md) and [PROVENANCE.md](PROVENANCE.md). Classify the work as an extension of a named existing component, third-party material, or a new independently licensable component. Document its purpose, exact paths, source history, authors, human decisions, AI assistance, upstream terms, changes and permission evidence. Keep private agreements out of Git.
- **Never copy a neighboring SPDX header by default.** Preserve existing grants, copyright lines, modification notices, required notices, attribution and third-party exceptions, even across moves and rewrites. Do not infer ownership or commercial rights from Git authorship, prompts, AI output, a rewrite, writing from scratch or having no dependencies. Never retroactively restrict a permissive grant.
- The recorded dual grant covers the approved Legion scope only. Treat separately licensed additions as undecided. **Obtain Bryan Maynard's explicit, recorded approval before applying PolyForm or extending permissive terms to a new independently licensable component.** Confirm the responsible licensor and rights to grant both sets of permissions. Obtain necessary contributor permissions; a commit, pull request or passing test is not approval.
- **If classification, permission or provenance is uncertain, stop before introducing, committing or distributing the affected work.** Present the evidence, unresolved questions and proposed boundary to Bryan. Seek rightsholder or legal review where needed. Do not guess, invent a license, or add an inventory exception to make tests pass.
- Record reviewed paths in [the inventory](LICENSES/inventory.tsv). Update source SPDX identifiers, package/workspace metadata, license texts, component and distribution notices, credits, README, licensing policy, provenance record and release/wiki documentation together as applicable. Never label a mixed package solely MIT OR Apache-2.0. Flag any external documentation still pending.
- Run `make test_licensing` before committing and again on the release checkout, in addition to the tests below. Add positive and negative diagnostics for any new boundary. Review the inventory diff against the decision record, including moved, deleted, generated and bundled files. Automation checks consistency, not authorship, consent or legal clearance.

## Composition authoring: agreed direction

Use [Compositions](https://github.com/bsgbryan/legion/wiki/Compositions) for named, reusable combinations of behavior. They can reference components, systems, resources, rules, events, parameters, entity definitions, constraints, tests and other Compositions. A Composition is not a service permission. These are development requirements, not claims about features already implemented.

- **Start with intent.** Natural language is the primary authoring interface. Keep resolved definitions human-readable, reviewable, versionable and directly editable. A future visual editor should edit the same definitions, not create a second source of truth. Never require an AI provider to inspect, rebuild or run an accepted game.
- **Resolve ambiguity before implementing.** Separate explicit requirements, existing conventions, accepted defaults and unanswered questions. Ask about material differences in gameplay, permanence, failure, cost or trust. Record decisions and observable examples, not private conversations. On follow-up requests, change only affected definitions; explain what was reused, added, changed, left alone and verified. Preserve manual edits.
- **Reuse before generating.** Search for compatible behavior, then prefer reference → configuration → composition → new named Composition from existing primitives → compatible extension → new Rust primitive. Explain why simpler options fail. Keep game names and appearance separate from implementation identity. Match by meaning, then independently check contracts, dependencies, versions, access, target support, budgets and licensing. Similar wording is not evidence of equivalence.
- **[Discover generously. Reuse conservatively.](AUTHORING.md#discover-generously-reuse-conservatively)** Search across authorized domains for relevant ideas. Distinguish a useful analogy from a misleading name and from verified, selectable behavior. Explain what transfers and what still needs evidence.
- **Keep new work local.** Start in the narrowest game or project scope. Automatically propose promotion to project or shared Legion scope when reuse or other evidence warrants it. Show consumers, generality, alternatives, rights, compatibility, tests and costs. Never silently publish, promote or expose private game content. Promotion requires explicit maintainer approval.
- **Respect configurable trust boundaries.** Distinguish ordinary data edits, new executable Rust, shared changes and privileged host access. Only automate integration where policy expressly allows it. If policy is absent or unclear, stop at a proposal. Require human approval for sensitive changes, shared promotion, new licensing boundaries and privileged OS work. Neither generated tests nor a manifest grants authority. Do not let an agent expand its own permissions.
- **Make generated work ordinary reviewed software.** Specify preconditions, effects, failure cases, limits, ordering, resource access and compatibility first. Derive independent expected results from the agreed behavior. Require the same documentation, provenance, safety checks and seven validation categories as hand-written work. Report unsupported guarantees; green tests do not prove intent or arbitrary code safety.
- **Build deterministic tools first.** Expose discovery, inspection, change proposals, validation and builds to external agents through a provider-independent composition protocol. An optional first-party AI interface can follow, using the same tools and gates. Keep intent, resolved choices and pinned dependencies distinct from the derived binary manifest. No model calls, prompt replay, interpreted rules or AI dependencies in gameplay. Validate data and trust executable extensions separately at build time.

## Phase 24 contract boundaries

Use Compositions from a single property up to a whole simulation. Combine smaller behaviors through explicit bindings, not inheritance. Distinguish reusable definitions, named configured variants and individual instances; never broaden an edit silently. Model native primitives and declarative trigger/condition/action combinations as build-time requirements. Require explicit failure semantics (independent, conditional, all-or-nothing or best effort); never infer atomicity from the order of operations. Keep optional presentation separate from authoritative effects. Validation of declared support is not proof that executable Rust meets its contract.

## Phase 25 discovery boundaries

Bryan approved the hosted, in-memory Catalog and bounded cooperative reuse planning. Keep definitions authoritative and indexes disposable. Search only explicitly authorized scopes, filter before indexing and never resolve ambiguity by shadowing. Prefer Compositions; inspect primitive contracts when needed. No implicit network access, execution, sharing or promotion. Names, examples and semantic ranking are hints, not proof. Distinguish exact reference, configuration, partial coverage, conflicts, missing evidence and incomplete exploration. Never treat an exhausted budget as proof of absence. Check all selected dependencies against current review, permission, target, evidence, group and resource constraints before cost ranking. Count occurrences separately from shared code. Re-review altered inputs; never reuse stale permissions by name. Require explicit contracts for overlapping effects, sequencing or cross-root transactions. Preserve manual edits and propose changes without applying them.

## Phase 26 reproducibility

Bryan approved source v1, durable IDs, offline pinned builds, target-independent LG26 v1 requirements, separate host plans and explicit content slots. Follow [FORMAT.md](FORMAT.md). Preserve unrelated edits and comments. Sort lock records and edges by durable ID, use one LF line per package and never include timestamps, dense indexes or global churn. Test input permutations and isolated single-record updates. Never silently refresh a lock. Keep source, implementation and semantic compatibility distinct. Check every selected pin against the trusted provider and current approvals; decoding never authorizes execution. Keep diagnostic mappings separate from gameplay data. Report build costs separately from runtime performance. Lead with a recommendation; pause for consequential ambiguities and trust or licensing changes.

## Phase 27 authoring

Keep [LAP v1](PROTOCOL.md) independent of models, LG26 and the gameplay ABI. Share the dispatcher and explicit tool allowlist. Preserve bounded frames, session-local reviews and cursors, authorized files and exact diffs. Recheck the complete snapshot, active decisions, current trusted evidence, intent and policy before publication. Never treat a model response, protocol field, proposal ID or passing test as approval. Require independent human review for every mutation; never expose apply or recovery through MCP. Do not install or enable personal editor integrations without separate explicit consent. Preserve manual edits and restartable transaction recovery. Keep [the guide](AUTHORING.md), protocol, tests and wiki synchronized. Run `make test_protocol` on disposable copies and `make test_authoring` for native/Wasm budgets as part of `make test`.

## Phase 28 specialization

Follow [the specialization contract](SPECIALIZATION.md). Keep verified LG26 requirements, executable approvals, generated source and linked evidence distinct. Only emit closed Rust templates from exact reviewed pins and supported bindings. Never interpolate project strings into code or execute user-provided Rust. Recheck both targets. Preserve explicit atomic preflight, bounded turns, busy rejection, completed-only observations and separately pinned content. LAP may report plans and compare source bytes, never launch compilers or accept output paths. Run `make test_specialization` as part of `make test` on trusted copies. Require selection and omission controls, byte stability, measured storage and linked evidence. The fixture ABI is not the Frea SDK or HOS integration.

## Architecture and correctness

Legion is an independent Rust workspace shared by HOS and Frea. No third-party implementation dependencies. The core must compile without std, a heap, host I/O or an implicit clock. Rust uses two spaces. Keep callbacks bounded, handle exhaustion explicitly, protect identities against reuse, and defer structural changes until queries finish. The host owns input order, pacing and presentation. A yielded tick cannot consume fresh input or publish partial gameplay. Strict authoritative replay requires defined order, seed, time, arithmetic, overflow and serialization. Never make game rules depend on addresses, host scheduling, floating-point accidents or display output.

Only compiled Rust gameplay systems. No JavaScript systems, interpreted gameplay, runtime compiler or arbitrary plugins. Wasm is a black box for Frea; avoid per-entity host calls. HOS consumes native code. Consult Bryan before permanent catalog storage, changing durable identity or incompatible format changes. Keep documentation and versioned contracts synchronized with behavior; clearly mark proposals. Explain alternatives, hardware limits and what was actually measured. Never infer board speed from emulation.

## Mandatory validation

Every behavior addition or change requires thorough automated tests in all seven categories. Run `make test` including strict native and target builds. For HOS integration also run both QEMU suites sequentially, exactly one board feature at a time. Report failures, blocked checks, limitations and unverified hardware explicitly. Never weaken warnings, lint, diagnostics or tests. Document unsafe preconditions; prefer safe code. Require full public API documentation and deny linker messages on native builds.

1. Unit: normal, boundary, invalid and recovery cases in isolation.
2. Integration: actual consumers and artifacts, including HOS and Frea when affected.
3. Performance: native memory, work, latency and artifact budgets with environment and baselines.
4. Stress: sustained churn, exhaustion, contention where applicable, recovery and no lost work.
5. Diagnostics: exact expected failures without cascades; valid configurations clean.
6. Cross-platform conformance: identical logical state and ordered events per completed tick on compatible targets, not raw memory equality.
7. Specialization: inspect emitted artifacts, reject unintended dependencies, exports, imports and unused functionality. Check selected vs omitted functionality once generation is approved.

## Write for the person making the game

Bryan approved the voice of [the disappearing blacksmith](README.md#060--the-disappearing-blacksmith). Keep that warmth, curiosity and rigor in guides, reviews, comments and commits. Imagine sitting beside a developer who has just changed their mind about a mechanic. *If weapons no longer break, why should the game still set aside memory for a till?* Ask the question before naming the optimization. Invite a prediction, try a small experiment, reveal the evidence and explain why it changes the design. Teach enough for a reader to repeat it or disagree.

Be generous with explanations, not with hype. Let a surprising result breathe. Use a little humor when it helps, never at the learner’s expense. Explain unfamiliar terms without assuming ignorance. Preserve personal voices and attributions. Use “we” for documented work, not invented human experience; distinguish Bryan’s choices, AI assistance and actual measurements. Share useful mistakes and remaining questions, not private transcripts. Ask Bryan when an example changes the meaning of gameplay or a public promise. Never imply an idea shipped because it makes a good story.

### Match the document to the reader’s next question

- **README:** help a curious game maker decide whether to explore. Start with something playable or observable, one short path to try it and a link deeper. Separate current capabilities from the destination.
- **Wiki and tutorials:** follow a mechanic from question to decision to experiment. Give prerequisites, safe commands, expected observations, an interesting negative control, recovery and a next step. Keep the reader involved rather than narrating a changelog.
- **Architecture and decision records:** trace data, ownership, authorizations and costs across package and host boundaries. Explain why this approach, what the simpler alternative would cost and when to revisit it. See [the two runtime paths](ARCHITECTURE.md).
- **Specifications:** make [source and LG26](FORMAT.md), [LAP](PROTOCOL.md) and [specialization](SPECIALIZATION.md) independently implementable. Use exact versions, units, ordering, widths, lifetimes, budgets, error semantics, valid and rejected examples, compatibility and migration. Label proposals. Maintain one normative source per contract.
- **API references and rustdoc:** answer “What can I call now?” Include a real caller, inputs, ownership, effects, bounds, completion, failure, retries and invalidation. Draw a sharp line between portable APIs, generated code, test exports and proposed SDKs.
- **Validation, troubleshooting and release notes:** explain the symptom, safe reproduction, expected result, likely cause and recovery. State what changed for consumers, migration and known gaps. Report workload, target, toolchain, units, baseline and budget. Keep estimates, measured layouts, linked artifacts and gameplay timing distinct.
- **Code comments:** capture the invariant or decision that might otherwise be accidentally undone. Explain an unsafe precondition, ordering dependency, exhaustion rule or counterexample. Preserve credits. Don’t restate the code.
- **Commit boundaries:** For authorized work, make a separate local commit at each smallest independently reviewable, validated milestone, checkpoint or accepted suggestion. Keep a behavior with its required tests, contract, provenance and inventory. Split unrelated ideas, not a working change into broken fragments. Review the staged diff; exclude unrelated or concurrent edits. If a dependency cannot be separated safely, explain why before combining work.
- **Commit voice:** Each collaborator writes their own detailed message in their own voice. Lead with the question a maintainer can test, not a transcript or an imitation of someone else. State the evidence and its limits. A local commit never authorizes publication.
- **Commits:** use a concrete, searchable imperative subject, e.g. “Let the crystal give more health without rebuilding the game”. For substantial changes explain the player’s problem, why it matters, what changed, the alternative or tradeoff, how we checked it, remaining uncertainty, credits and migration. Keep typo fixes short. Don’t manufacture drama, repeat a diff or treat this as permission to commit.

### Use complementary views

Show a dependency graph for selection, a sequence for a yielded tick, a state machine for a session, a table for exact costs. Choose views that answer different questions. Give each Mermaid diagram a plain-text takeaway; use short labels, narrow layouts and meaning independent of color. Pair measured charts with values, units, environment and a reproducible check. Don’t draw a proposed arrow as a live dependency. Check examples, links, rendered diagrams where possible and contract parity; disclose unverified rendering. Synchronize affected guides, wiki and tests without rewriting unrelated sections.

## World simulation direction and checkpoint

**HOS is a bare-metal runtime for Legion. Frea is a browser runtime for Legion.** That’s Bryan Maynard’s vision. The hosts may draw different rivers; they shouldn’t tell different histories. Today HOS pins the portable core and Frea has browser experiments, not a shared production host contract.

Bryan approved worlds independent of participation, including sealed worlds. Games, objectives, input devices and viewers are optional. Model participation as a Composition: distinguish observation, permitted influence and control from an agent’s identity. Never equate camera access with knowledge or authority. Model perception, beliefs, bounded memory, goals and structured communication in compiled simulation code. No runtime model dependency. Preserve consequences when nobody hears a conversation.

Follow [the island design](ARCHITECTURE.md#a-world-without-a-player). Share meaningful properties across simulation and procedural presentation. Adapt presentation to hardware without changing authoritative history, available actions or authorized information. Never silently shrink a world to fit. Keep model integration, GPU acceleration and new toolchains separate proposals requiring review.

**Bryan Maynard approved implementation of all twelve Phase 29 deliverables in [WORLD.md](WORLD.md), targeting Legion 0.7.0.** Deliverable 1 established the contract in source `29b19e0` and wiki `931ffae`. Deliverables 2–12 completed the headless proof in the published 0.7.0 source (`31231cd`, companion wiki `579bbba`). Run `make test_world` as part of `make test`; see [the evidence](WORLD.md#measured-proof). The [current handoff](CONTINUITY.md) distinguishes subsequent design and browser experiments from production Phase 30 implementation authority. Apply the licensing, provenance, correctness and seven-category validation requirements above. Keep the contract, tests and wiki synchronized; distinguish expected results from measured evidence.

This approval covers the headless Ferry proof, not a production ABI, permanent save format, host integration or publication. Preserve Frea’s TypeScript ECS and HOS v0.33.0’s existing core pin. See the [roadmap](https://github.com/bsgbryan/legion/wiki/Build-pipeline) for the proposed browser host (30), native host (31) and persistent island (32). Obtain separate approval before publishing. Recheck source and wiki working trees, upstream tips and release licensing before pushing.

## A Life of Her Own · 0.8.0

Bryan approved all twelve headless river deliverables and the original AI-assisted example and verification content under the existing Legion terms to the extent held. See [the river contract](RIVER.md) and [provenance](PROVENANCE.md). This does not authorize a host integration, game release, new license boundary or publication.

**Determinism is not a scripted answer.** Even in prototypes, derive behavior from state, evidence, accepted commitments and meaningful elapsed time or deadlines, never a magic tick, scenario ID, test flag or an expected outcome. Schedule external stimuli in fixtures; keep predicted ticks and results in independent oracles. Move the cause, remove it, mask it, and check the response follows what the inhabitant could know. Test suppression, expiry, overflow and save/restore on both sides of the decision. Reviewers should ask what would happen on a different evening. World properties describe the river, not how anyone must feel about it.

## The Empty Place on the Dock · 0.10.0

Bryan approved the twelve headless deliverables and experimental RIV3 in [RIVER.md](RIVER.md). Implementation access is not simulated knowledge. The simulation may know everything it needs to establish what happened. An inhabitant may know only what they have had an opportunity to learn. **The absence of an observation is not automatically an observation of absence.** Compare identical scenes with different coverage. Preserve uncertainty through interruptions and restoration. Do not infer an explanation, an emotion or an identity from a vacancy.

## What Did You Have in Mind? · 0.11.0

Bryan approved the twelve hosted authoring investigation deliverables. **Never manufacture a creative decision to compensate for a missing technical capability, or a technical requirement to compensate for an unresolved creative decision.** An incomplete search is not missing behavior; a plausible interpretation is not an accepted decision. Ask only consequential questions. Explain why, show contrasting outcomes and recommend a path where warranted. Defer incidental details. An effect establishes only its stated consequences, not its converse or its exclusions.

[Prioritize clarifications](AUTHORING.md#which-question-comes-first) by how much the answer changes the requested behavior, especially when other decisions depend on it. Propose preserving unrelated established behavior; never treat the proposal as accepted or hide a conflict.

[Keep technical uncertainty with the tool](AUTHORING.md#whose-uncertainty-is-it) (Tess’s principle). Preserve settled decisions, report what remains unknown and offer a safe next check. Never turn a failed search into a creative question or an ambiguous outcome into permission to retry.

One Composition may span multiple execution domains. Classify individual computations, not entire concepts. The design-time agent proposes meanings, reuse, gaps, questions and alternatives. The deterministic validator checks contracts, bindings, permissions, dependencies, accepted constraints and budgets. The execution planner filters reviewed equivalent implementations by target, numerical requirements, data movement, synchronization, failure and measured cost. The specializing compiler emits only approved selections, excludes unused work and supplies reproducible artifact evidence. These are responsibility boundaries, not claims of GPU support. No model in gameplay, executable approval by inference or GPU selection from labels.

**Future artifact-only trial:** When Bryan supplies the captain request, Mira and Tess must work independently in fresh isolated contexts with only that request and identical approved, code-free artifacts. No repository, code, internal guidance, prior conversation, private notebooks, answer key, external search or peer solutions. No general LAP tools or shell. Freeze both proposals before comparing. If isolation cannot be established, stop and report a non-blind rehearsal instead of claiming a blind result. See AUTHORING.md. No trial or discussion rounds consumed by building the tools.

**Dark Mode is mandatory for every diagram.** Use theme-aware high contrast for labels, nodes, arrows and annotations against actual backgrounds. Never depend on color alone. Check rendered diagrams at reading size in Dark Mode; disclose unavailable previews and include a plain-text equivalent.
