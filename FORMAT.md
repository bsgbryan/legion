# Legion game formats · Phase 26

Source and the accepted lock are build inputs. LG26 records resolved gameplay requirements, not executable code or host approval. Source `format=1` and LG26 version 1 are separate checks; lock text has no version header.

**Identity.** An ID is nonzero, exactly 32 lowercase hexadecimal digits in text, or 16 bytes in display order (big-endian). Persist host-supplied IDs across renames and moves. Source and implementation revisions use the same representation; the provider must keep these labels immutable. They are not content proofs. Dense indexes are local to one build.

## Source v1 (`source.rs`, `game.rs`, `identity.rs`)

UTF-8, LF or CRLF, final newline optional. Per document: at most 1 MiB and 16,384 headers plus assignments. In this grammar `ws` is zero or more ASCII spaces or tabs, `gap` one or more. Literals are case-sensitive.

```text
line   = ws [ (header | field) ws ] [ '#' comment ]
header = '[' ws ('game' | ('variant' | 'instance') gap name) ws ']'
field  = key ws '=' ws scalar
key    = name ('.' name)*
name   = [A-Za-z_][A-Za-z0-9_-]*
scalar = -?[0-9]+ | 'true' | 'false' | string
```

Integers must fit `i64`; leading zeros and `-0` are legal. Strings use double quotes; only `\"` and `\\` escape characters. `#` is literal inside strings; otherwise a comment consumes the rest of the line. Reject Unicode controls even in comments, except tabs outside strings. Assignments belong to the preceding header. Reject duplicate full sections (normalize kind/alias spacing to one space) per document and duplicate keys per section.

`Document::parse` accepts fragments. Diagnostics use label, one-based line and UTF-8 byte column. `replace` edits only an existing value token. `canonical` sorts full section names and keys lexically, emits compact `[section]` and `key=value` records with normalized decimal integers and escaped strings, LF between records, no comments or final LF.

`Project::read` applies this closed schema. IDs are quoted; `K` is a whole dotted key suffix. Module labels and participants are nonblank strings.

| Section | Required | Optional, repeatable by distinct key |
|---|---|---|
| `[game]` | numeric `format=1`, `id`, integer `tick` (1–4,294,967,295 ticks/s) | `include.K` = module label |
| `[variant alias]` | `id`, `package` ID | `value.K` = scalar |
| `[instance alias]` | `id`, exactly one of `package` ID or `variant` ID | `value.K` = scalar, `role.K` = participant |

Only the named root has `[game]`. Select it and its direct includes from a supplied map (≤256 total); reject missing or repeated labels, including self. No path lookup, recursive imports or implicit discovery. All selected instances participate (1–255), sorted by ID. Game, variants, instances and locked packages have disjoint logical identities. Aliases and module/section locations are diagnostic only.

Resolve variants by ID across modules, never by alias. Instance values override variant values, then contract defaults fill omissions. Limit each values and roles map separately to 256 entries per source section and per resolved occurrence. Build verifies the accepted lock, unique selected contract names and direct pins for nested parts. It validates independent parts under a synthetic `game` instance against the environment, deriving resolved values, total cost and rule order. Expansion includes the synthetic root (≤256 occurrences, depth ≤32).

## Offline lock (`locking.rs`)

Roots are the distinct direct package IDs of instances after variant resolution. Resolve only from supplied declarations (≤65,536); reject duplicate available IDs or duplicate input roots. In the reachable closure reject missing packages, cycles and duplicate direct edges. Maximum 4,096 packages and 32,768 edges total.

```text
record = ('root' | 'package') SP id SP source_revision SP implementation_revision (SP dependency_id)* LF
```

One record per selected ID, strictly ascending across both tags; use `root` even if also a dependency. Direct dependency IDs strictly ascend within each line. Exactly one ASCII space per `SP`, no quotes, comments, summary or blank lines. Empty closure = zero bytes. Parsing caps input at `4096 × 107 + 32768 × 33` bytes, resolves the graph, rejects unreachable records and requires byte-identical re-rendering.

Input order and unrelated declarations do not shift pins: lines use IDs, not indexes. `verify` requires exact equality, never refreshes. `propose_update` returns a separate candidate and sorted ID lists: added, removed or changed records (including root status), and their direct/transitive consumers. Traverse reverse edges separately in old and new graphs, then union; a changed consumer can appear in both lists. Retain the candidate explicitly or discard it. No network or filesystem I/O.

## LG26 v1 wire layout (`manifest.rs`)

Maximum 16 MiB including directory. Packed fields, no padding. Integers are little-endian **except IDs and revisions**, which retain display order. All counts, lengths, offsets and indexes are `u32`. `list(T)` is an element count then that many consecutive `T`s. `text` is a byte length then ≤4,096 valid UTF-8 bytes, no terminator or normalization. `scalar` starts with a `u8` tag: `0` + two's-complement `i64`, `1` + `u8` (0 false, 1 true), `2` + `text`. No other tags or boolean bytes.

| Byte offset | Field |
|---:|---|
| 0 | ASCII `LG26` |
| 4, 6 | `u16` version 1, `u16` required features 0 |
| 8, 12 | total file bytes, section count 4 |
| 16 | game ID |
| 32, 44, 56, 68 | directory entries: kind, absolute byte offset, section byte length (12 bytes each) |

Sections follow contiguously from byte 80 in this exact order. Package references are zero-based positions in section 2, not file offsets.

| Kind | Payload in wire order |
|---:|---|
| 1 | `tick:u32`, declared `bytes:u64`, declared `work:u64` |
| 2 | `list(package)`; package = ID, source revision, implementation revision, `list(dependency index)` |
| 3 | `list(occurrence)`; occurrence = ID, variant ID (16 zero bytes if absent), package index, `list(key:text, value:scalar)`, `list(role:text, participant:text)` |
| 4 | `list(path:text)` in execution order, **not** lexical order |

### Minimal manifest: `single_package_golden` (208 bytes)

Here `ID(n)` means 15 zero bytes followed by byte `n`. Header: version 1, features 0, length 208 (`d0 00 00 00`), count 4, game `ID(1)`. Each row gives the directory triple and payload field starts in decimal.

| Kind | Offset | Length | Fields at absolute offsets |
|---:|---:|---:|---|
| 1 | 80 | 20 | 80: tick 60; 84: bytes 0; 92: work 0 |
| 2 | 100 | 56 | 100: count 1; 104: ID(2); 120: ID(3); 136: ID(4); 152: edge count 0 |
| 3 | 156 | 48 | 156: count 1; 160: ID(5); 176: absent variant; 192: package index 0; 196, 200: both counts 0 |
| 4 | 204 | 4 | 204: path count 0; EOF at 208 |

### Independent decoder (`decode.rs`, `Game::check`)

1. Use bounded cursors and checked arithmetic. Check size, magic, version, features, exact length, section count and nonzero game ID. Require kinds 1–4 in order and each offset equal to the current payload cursor. Slice exactly each declared length; reject truncation, gaps, overlaps and leftover bytes in any section or file. Check counts before allocating or iterating. Require nonzero tick.
2. Read packages in strictly increasing ID order under the lock limits. Save bounded edge slices until all IDs are known (forward references are legal). Resolve strictly increasing, in-range dependency indexes. Reject zero IDs or revisions; only the absent variant has a zero sentinel.
3. Read 1–255 occurrences in strictly increasing ID order. Resolve in-range package indexes. For each map require ≤256 keys in strictly increasing UTF-8 byte order. Keys and role participants must be nonblank after trimming, without `/` or Unicode controls. Choice payloads need only satisfy wire text rules. Never sort or overwrite malformed input to repair it.
4. Derive roots from distinct occurrence packages. Check the exact acyclic closure, rejecting unreachable packages. Enforce disjoint game, occurrence, package and distinct variant IDs; repeated uses of a variant must name the same package.
5. Preserve up to 65,536 unique paths. Each is `game/<occurrence-id>/<segment>[/<segment>…]` with an existing lowercase hex occurrence ID and at least one suffix segment, all nonblank after trimming. Structural decoding does not derive paths or costs from contracts.

## Acceptance and target planning (`targets.rs`)

`decode` checks structure only. `checked` also compares the entire game with an independently rebuilt accepted game. A valid replacement, lock or ID cannot grant authority. Keep reviewed bindings and service grants outside the artifact.

`Host::plan` rejects duplicate approvals and checks every selected pin against its host approval, including both revisions and direct dependencies. Require target support (HOS native or Frea Wasm), declared determinism, nonblank origin and evidence, granted permissions, known content parameters, no effect/exclusion overlap and known code bytes summed once per package within budget (excluding platform overhead). Revalidate contracts, bindings, cost and order against the host environment. The result is a target, code estimate and dense package list, not generated or linked code.

`Host::classify` must plan both games on the same host. Equality is `Unchanged`; only substitutions of existing values in explicitly approved content slots are `Content` (re-pin for replay). Other valid changes are `Recompile`; failed planning is an error. Presentation stays outside LG26. These checks do not authenticate revisions, prove Rust behavior, determinism or measured performance, authorize execution, or guarantee save compatibility.
