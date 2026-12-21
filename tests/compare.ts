// SPDX-License-Identifier: MIT OR Apache-2.0
import { equal, fixture } from './fixture'

const { run: replay, native, size } = await fixture('target/probe.wasm', 'target/native.txt', 'replay', 65536)
equal(native.length, 65 * 17, 'native replay length')
for (let i = 0; i < 17; i++) {
  let expected = i
  for (let tick = 0; tick <= 64; tick++) {
    equal(native[tick * 17 + i], expected, `native tick ${tick} row ${i}`)
    equal(replay(tick, i) >>> 0, expected, `Wasm tick ${tick} row ${i}`)
    expected = (3 * expected + 1) >>> 0
  }
}
equal(replay(65, 0), -1, 'invalid tick')
equal(replay(1, 17), -1, 'invalid row')
console.log('1,105 native/Wasm values agree with reference;', size, 'bytes, no imports')
