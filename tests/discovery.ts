// SPDX-License-Identifier: MIT OR Apache-2.0
import { equal, fixture } from './fixture'

const { run, native, size } = await fixture('target/discovery.wasm', 'target/discovery.txt', 'discover', 256 * 1024)
// Visible aliases, order, partials, incremental code, persistent bytes, roots,
// exhaustion, exact rejection, attempts, invalid case.
const expected = [2, 1, 2, 12, 8, 1, 1, 1, 3, 0xffffffff]
equal(native.length, expected.length, 'native discovery count')
for (const [i, value] of expected.entries()) {
  equal(native[i], value, `native discovery ${i}`)
  equal(run(i) >>> 0, value, `Wasm discovery ${i}`)
}
equal(run(3), 12, 'discovery recovery')
console.log('Ten native/Wasm discovery observations agree;', size, 'bytes, no imports')
