# Legion project context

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

## Architecture and correctness

Legion is an independent Rust workspace shared by HOS and Frea. No third-party implementation dependencies. The core must compile without std, a heap, host I/O or an implicit clock. Rust uses two spaces. Keep callbacks bounded, handle exhaustion explicitly, protect identities against reuse, and defer structural changes until queries finish. The host owns input order, pacing and presentation. A yielded tick cannot consume fresh input or publish partial gameplay. Strict authoritative replay requires defined order, seed, time, arithmetic, overflow and serialization. Never make game rules depend on addresses, host scheduling, floating-point accidents or display output.

Only compiled Rust gameplay systems. No JavaScript systems, interpreted gameplay, runtime compiler or arbitrary plugins. Wasm is a black box for Frea; avoid per-entity host calls. HOS consumes native code. Do not design or implement the build-time catalog or manifest until consulting Bryan. Keep documentation and versioned contracts synchronized with behavior; clearly mark proposals. Explain alternatives, hardware limits and what was actually measured. Never infer board speed from emulation.

## Mandatory validation

Every behavior addition or change requires thorough automated tests in all seven categories. Run `make test` including strict native and target builds. For HOS integration also run both QEMU suites sequentially, exactly one board feature at a time. Report failures, blocked checks, limitations and unverified hardware explicitly. Never weaken warnings, lint, diagnostics or tests. Document unsafe preconditions; prefer safe code. Require full public API documentation and deny linker messages on native builds.

1. Unit: normal, boundary, invalid and recovery cases in isolation.
2. Integration: actual consumers and artifacts, including HOS and Frea when affected.
3. Performance: native memory, work, latency and artifact budgets with environment and baselines.
4. Stress: sustained churn, exhaustion, contention where applicable, recovery and no lost work.
5. Diagnostics: exact expected failures without cascades; valid configurations clean.
6. Cross-platform conformance: identical logical state and ordered events per completed tick on compatible targets, not raw memory equality.
7. Specialization: inspect emitted artifacts, reject unintended dependencies, exports, imports and unused functionality. Check selected vs omitted functionality once generation is approved.
