# Legion Authoring Protocol · LAP v1

Development operations for the [local village profile](AUTHORING.md). LAP is independent of MCP, natural-language providers, [LG26 v1](FORMAT.md) and the future gameplay ABI. Rust callers use `legion_authoring` directly. A `Profile` supplies trusted bindings, host facts, permissions and budgets. The local adapter fixes these at build time; requests cannot supply them.

## Transport

`legion [--json] OP ROOT [key=value ...]` runs one request. Argument names are unique, values are strings; split at the first `=`. JSON success is `{"lap":1,"rows":[{"status":"verified"}]}`. Each row maps strings to strings, including decimal numbers and `true`/`false`. Errors return nonzero and `{"lap":1,"code":"conflict.stale","message":"project or validation changed","subject":"proposal"}`. Human output and Rust debug descriptions are for display, not stable subformats.

`legion mcp ROOT` accepts newline-delimited UTF-8 JSON-RPC 2.0 on stdin, one object per line, replies on stdout until EOF. No batches, duplicate keys or more than 48 container levels. Use string or integer IDs. Maximum 65,536 input bytes per frame excluding terminator; oversized lines are drained. CLI operation arguments have the same total key/value byte budget. Response budget 262,144 bytes including MCP wrapping; proposals reserve half for escaping. Large outputs may not round-trip as input. File loading is limited to 4 MiB per UTF-8 file, with stricter format limits. Only existing unaliased regular `Game.legion`, `scene.legion`, `Game.lock` and optional `Decisions.lap` are authorized. No parent traversal or symlinks.

- MCP `2025-11-25`: `initialize` with protocolVersion, capabilities and clientInfo, then `notifications/initialized`. Check the returned version before proceeding.
- MCP `2026-07-28`: send `params._meta` with `io.modelcontextprotocol/protocolVersion` set to that version and `io.modelcontextprotocol/clientCapabilities` an object on each request. Optional `io.modelcontextprotocol/clientInfo`. Supports `server/discover` with this metadata. Transport negotiation is per request; the local process still owns one LAP session.
- `ping`, `tools/list` and `tools/call` only beyond lifecycle/discovery. Prefix operations with `legion_` and replace dots with underscores. No resource, prompt, task, approval or recovery tools. Synchronous calls cannot be interrupted by a later cancellation notification.

After initialization:

```json
{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"legion_catalog_search","arguments":{"term":"Haste"}}}
```

Parse LAP JSON in the single text content item. Inspect `isError` first: schema errors may be plain text. JSON-RPC faults include parse `-32700`, invalid request `-32600`, method `-32601`, params/tool `-32602`, not initialized `-32002` and unsupported metadata version `-32022`. Notifications produce no tool calls or replies.

## Operations

Brackets denote optional fields. No operation in this table writes files. Accepted-state operations never read a pending change as if accepted.

| Operation | Arguments | Rows |
|---|---|---|
| `project.capabilities` | none | operation, description, arguments |
| `project.status` | none | game, tick, instances, bytes, work, targets after checking pins, decisions and plans |
| `project.inspect` | none | status then id, module, section locations |
| `design.packet` | none | 20 public design-1 cards then three computation rows; no project snapshot |
| `design.review` | intent, effects [alternative, target, budget] | [design-1](#design-investigation--design-1) review with active decision IDs |
| `catalog.search` | [term, effect, limit, cursor] | scope, name, match, intent; exact search, not semantic proof |
| `catalog.inspect` | name | id, name, revision, implementation, contract, effects, parameters, roles, origin, evidence, claims |
| `catalog.consumers` | id | instance IDs for package or variant |
| `catalog.assess` | name, effects [roles, values, target] | name, missing, configured, work, bytes, code_bytes |
| `reuse.plan` | effects [roles, values, target, width, attempts] | incomplete, attempts, solutions, requested; then roots with assessment fields or rejected reason and subject |
| `change.propose` | intent and edit fields below | review summary then file, line (one-based), removed, added per changed file |
| `change.inspect` | proposal | fresh review including unresolved intent |
| `change.validate` | proposal | same, requiring resolved intent |
| `change.discard` | proposal | status discarded; clears session review |
| `change.history` | [limit, cursor] | all decision columns including superseded entries |
| `lock.inspect` | none | record per accepted pin |
| `lock.propose_update` | none | changed, consumers, lock; no implicit refresh |
| `manifest.build` | none | hex of accepted LG26 bytes |
| `manifest.verify` | hex | status verified after strict hex decode and comparison with accepted requirements |
| `target.assess` | [target] | target, code_bytes, packages |

`effects` is comma-separated. `roles` and `values` are JSON objects encoded as strings, respectively mapping names to participant strings and to integer, boolean or choice values. Target defaults to `native`; `wasm` is the other choice. Planning defaults to width 1 (maximum 4) and 64 attempts (maximum 256). `incomplete=true` does not establish absence. A partial match is not a solution.

### Phase 28 read-only extensions

The same dispatcher now exposes 24 operations. All six below rebuild the accepted village. They do not compile, link, open additional files, execute, apply or grant authority.

| Operation | Arguments | Rows |
|---|---|---|
| `build.plan` | none | instance, implementation, binding and ordered rules per selected occurrence |
| `build.estimate` | none | state_bytes, simulation_bytes, rules, packages per [layout contract](SPECIALIZATION.md) |
| `build.explain` | id | matching selected instance row, not a package ID |
| `build.compare` | amount | hypothetical decimal crystal amount 1–100; change is Unchanged or Content for the village |
| `artifact.inspect` | none | rust: exact generated Rust text, not a binary |
| `artifact.verify` | rust | status verified on exact text equality or `artifact.mismatch`; no path lookup |

### Pagination and sessions

Search and history default to 32 items, limit 1–64. Repeat the original arguments plus `cursor` from the trailing `next_cursor` row. There is one current cursor and one pending proposal per process. Continuing requires unchanged files and query. New successful proposals replace old ones. CLI invocations cannot continue another invocation’s session. IDs are neither global nor credentials.

## Edits and review

Supply nonblank `intent`, optional `convention`, `default`, `assumption`, `question`, and at most one source operation:

- `file section key value` sets a typed source literal. Use `section=variant red_crystal` without brackets.
- `file section alias` renames a variant or instance label without changing its ID.
- `file append` adds complete named source sections, including unique IDs.

Optionally include `decision` (one record without header) and/or `update_lock=true` (last). A change is required. Summary fields: proposal, intent, questions, assumptions, conventions, defaults, class, approval, affected, bytes_before/after, work_before/after, code_before/after, targets, lock_changed. Costs are declared. Review all removed and added text. Validation rebuilds against the complete snapshot and current profile, not the proposal ID alone.

`change.apply` (same arguments as propose) and `recover` (none) are terminal-only, with independent `/dev/tty` confirmation. See [transaction assumptions](AUTHORING.md#decide-before-publishing). Rust `Policy::Inspect` is the default; local and shared review require trusted callbacks. Recheck permissions and evidence, and keep them stable through publication. Revalidation compares derived results, not the identity of an external provider. The host must invalidate reviews if trust inputs change without changing those results. A valid plan does not authorize executable Rust.

## Decision history

An empty file means no decisions. Otherwise use `decisions 1` then LF-separated rows with nine mandatory tab-separated fields:

```text
id	module	section	field	value	rationale	example	provenance	supersedes
```

The column names above are explanatory, not a header row. Use a unique ASCII alphanumeric, underscore or hyphen ID other than `-`. Use a canonical typed literal, no control characters or surrounding whitespace. First record for a module/section/field names `-`; later records name that field’s current predecessor. Active records must match the source. Maximum 1 MiB and 16,384 records. Do not store private conversations. Create an empty history manually before first use.

## Failure handling

Fix `request.*`, `protocol.unknown` or `source.invalid` inputs; resolve `intent.unresolved` and `decision.conflict` with the author. Reinspect on `conflict.stale`. Review `dependency.invalid`, `parameter.invalid`, `identity.collision`, `compatibility.*`, `resource.limit`, `evidence.missing` and `authority.denied` rather than escalating access. `validation.failed` covers other invalid inputs. Investigate `transaction.failed` before retrying; `transport.io` means the local connection failed. Never infer publication from a request, a tool response or a lost connection.

## Design investigation · design-1

Read-only, hosted, independent of LG26. One closed public corpus: four village candidates and sixteen facets of the regular river profile. This is not a search of arbitrary projects. Sorted unique lowercase effect keys identify the declarations within this revision only. `design::cards()` derives names, intent, roles, required/provided state and inclusive parameter limits from the built-ins. The closed semantic declarations add prerequisites, explicit non-entailments, examples, counterexamples, selection boundaries and evidence scope. Commas separate tokens; `role.component` and `world.resource` distinguish state. Semantic edges are not a complete binding graph. Neither examples nor the absence of an exclusion establish guarantees. `design::execution()` separates computations and declares missing GPU evidence; unspecified computations remain unassessed.

`design::review` takes a proposed public intent summary (1–512 UTF-8 bytes, nonblank, no controls) and `effects` (1–8 unique comma-separated tokens, each 1–40 ASCII lowercase letters, digits or hyphens). Optional `alternative` is one distinct token with exactly one primary effect; it denotes a material fork supplied by the agent, not a second simultaneous requirement. `target` defaults to `native`; `wasm` and `gpu` are recognized. `budget` is a decimal card count 1–20, default 20. Reject invalid fields with `request.invalid`. The host agent interprets language; the checker does not parse intent prose or infer acceptance.

Summary first, then requested effects in key order, then any alternative. Scan the sorted prefix; follow only visible prerequisites once per branch, dependencies first. A truncated negative is `incomplete`, never a missing contract. A full miss is `missing-within-scope`; an unresolved or cyclic prerequisite is `missing-evidence`. GPU is `unsupported` for known closures. Other results distinguish reference, variable configuration and multi-part composition candidates. `not_entailed_by` lists explicit negative controls, not incompatible pairs. Forks end with an unresolved question, contrast and rationale instead of synthesis. Otherwise propose a local name, ordered deduplicated reuse and scoped gaps when there are parts or a complete search. Mixed scopes remain unverified; incomplete or unmet plans remain partial. This is not a binding, executable, saved decision or permission. No disk, network or model calls in the library.

The shared CLI/MCP `design.review` adapter first checks current source, pins, decisions and both village plans. A conflict blocks review. Summary `active_decisions` lists non-superseded IDs in history order (comma-separated, 4,096 bytes maximum or `resource.limit`). Consult `change.history` in ordinary review for those constraints, not stale entries. No implied match between field decisions and English. `design.packet` bypasses project reads entirely; only the fixed public fixture is authorized here. Card rows have `scope`; execution rows have `computation`. Neither endpoint changes a proposal or file. Neither grants trial participants access to LAP.
