// SPDX-License-Identifier: MIT OR Apache-2.0
import { equal, fixture } from './fixture'

const { run, native, size } = await fixture('target/authoring.wasm', 'target/authoring.txt', 'authoring', 640 * 1024)
// Two gates contribute twice to state and work, but share one code package.
const costs = [5, 16 + 2 * 8 + 8 + 16, 3 + 2 * 2 + 2 + 2, 4 * 64, 4 * 64]
const expected = [
  10, ...costs,
  20, ...costs,
  11, 1, 1, 1, // line, only crystal affected, identical lock, configuration
  0, 1, 0, // review calls: inspect-only, explicit refusal, unresolved intent
  0, 0, 0, // stale root, included module and lock must all fail before review
  1, // fresh approval publishes the exact candidate
  ...new TextEncoder().encode(
    'Game.legion\0' +
    'value.amount = 10 # Maximum health only; do not heal.\n\0' +
    'value.amount = 20 # Maximum health only; do not heal.\n\0',
  ),
  ...new TextEncoder().encode([
    'composition-candidate', 'candidate', 'composition-candidate', 'candidate',
    'unsupported', 'partial', 'incomplete', 'incomplete',
    'configuration-candidate', 'ambiguous', '',
  ].join('\0')),
]
equal(native.length, expected.length, 'native authoring count')
for (const [i, value] of expected.entries()) {
  equal(native[i], value, `native authoring ${i}`)
  equal(run(i) >>> 0, value, `Wasm authoring ${i}`)
}
equal(run(expected.length) >>> 0, 0xffffffff, 'no trailing observations')
equal(run(-1) >>> 0, 0xffffffff, 'invalid index')
equal(run(6), 20, 'authoring recovery')
console.log(expected.length, 'native/Wasm authoring observations agree;', size, 'bytes, no imports')
