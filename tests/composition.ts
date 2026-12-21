// SPDX-License-Identifier: MIT OR Apache-2.0
import { equal, fixture } from './fixture'

const { run, native, size } = await fixture('target/composition.wasm', 'target/composition.txt', 'inspect_plan', 128 * 1024)
// Decimal digits: parameter, bytes, work, b before a. Then four errors and an invalid request.
const expected = [18221, 98221, 101, 102, 103, 104, 0xffffffff]
equal(native.length, expected.length, 'native plan count')
for (const [i, value] of expected.entries()) {
  equal(native[i], value, `native case ${i}`)
  equal(run(i) >>> 0, value, `Wasm case ${i}`)
}
equal(run(0), expected[0], 'recovery after invalid request')
console.log('Native/Wasm plans and diagnostics agree;', size, 'bytes, no imports')
