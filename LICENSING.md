# Legion licensing

Bryan Maynard explicitly approved MIT OR Apache-2.0 for the independent Legion core, compiler, manifest, catalog, runtime, ABI, TypeScript SDK, tests and tools, to the extent he holds the necessary rights. Either license may be chosen. Preserve existing grants, attribution, exceptions, upstream texts and modification notices. See PROVENANCE.md and LICENSES/inventory.tsv. MayB Games is not the owner or licensor. No special commercial rights are claimed. Independently review additions outside the approved scope and all third-party material before use. Git identity and AI assistance do not establish ownership. Never publish private agreements. Check the inventory and run make test_licensing before commit and again on release checkout; tests are not legal clearance.

## Inventory review

Classify each path before adding it. Record its history, human direction, AI assistance, permissions and changes in PROVENANCE.md. Maintain the tab-separated path, group, kind and digest list manually. Digests pin full license and credit texts, and the source attribution lines on adapted files. Inspect the entire diff, moved and removed paths, build metadata, dependencies and generated outputs. A passing audit cannot prove consent. Keep third-party exceptions separate, request explicit review for new boundaries, and recheck bundled artifacts at release.

The portable core and the Composition tooling (including the Phase 25 in-memory catalog and Phase 26 source, lock and manifest tooling) are separate workspace members under the approved Legion terms. Neither has package dependencies. The tooling is not linked into the core. Review both manifests, their lock entries and the inventory before adding a member or dependency.

The village `.legion` files are inventoried example sources under the recorded grant. Its checked-in `Game.lock` is reviewed fixture metadata, not permission to distribute any implementation. Review each real project’s inputs and artifacts separately.

Phase 27 adds two hosted packages under the approved Legion tools/SDK grant. Only `legion-cli` → `legion-authoring` → `legion-composition` path dependencies are approved. The core and Composition packages remain dependency-free. Review protocol behavior separately from third-party implementations; no MCP library is bundled.

Phase 28 extends the approved compiler and runtime: `legion-cli` now uses both `legion-authoring` and `legion-compiler` for read-only build reports; `legion-compiler` uses only `legion-authoring`; `legion-gameplay` has no dependencies. Generated village simulations select portable gameplay directly without linking hosted tools. The Phase 27 graph above describes that release. Review emitted source, selected implementations and actual linked artifacts before distribution.

Phase 29 extends the existing `legion-gameplay` runtime and tests under the recorded terms, without new packages or dependency edges. The headless Ferry uses handwritten Rust and test-only native and Wasm probes. See [the reviewed paths](PROVENANCE.md#phase-29--headless-ferry-implementation-070); `target/phase29/` is disposable build output, not a distribution.

The 0.8.0 headless river demonstration, authored behaviors, compiler selection and validation extend the existing Legion runtime, tooling and examples under Bryan’s recorded approval in [PROVENANCE.md](PROVENANCE.md). No package or dependency added. This decision does not license an independent island game. Review actual artifacts separately before distribution.

The 0.9.0 headless testimony fixture extends the same reviewed Legion runtime, authoring, compiler, examples and tests. See [the approval and path record](PROVENANCE.md#something-worth-seeing--090). No new license boundary.

0.10.0 extends the same headless fixture and verification under the [recorded approval](PROVENANCE.md#the-empty-place-on-the-dock--0100). No separate game, imported character or new grant.

0.11.0 extends the existing hosted Composition catalog, LAP tools, guidance and verification under the [recorded scope](PROVENANCE.md#what-did-you-have-in-mind--0110). No new dependency, implementation grant or executable backend.
