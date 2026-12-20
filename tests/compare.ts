// SPDX-License-Identifier: MIT OR Apache-2.0
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const bytes = readFileSync('target/probe.wasm')
const module = new WebAssembly.Module(bytes)
assert.deepEqual(WebAssembly.Module.imports(module), [])
assert.deepEqual(WebAssembly.Module.exports(module).filter(e => e.kind === 'function').map(e => e.name), ['replay'])
assert(bytes.length < 65536, 'unexpected code growth in the single-system release fixture')
const { replay } = new WebAssembly.Instance(module).exports as { replay: (t: number, i: number) => number }
const native = readFileSync('target/native.txt', 'utf8').trim().split('\n').map(Number)
assert.equal(native.length, 65 * 17)
for (let i = 0; i < 17; i++) {
  let expected = i
  for (let tick = 0; tick <= 64; tick++) {
    assert.equal(native[tick * 17 + i], expected)
    assert.equal(replay(tick, i) >>> 0, expected)
    expected = (3 * expected + 1) >>> 0
  }
}
assert.equal(replay(65, 0), -1)
assert.equal(replay(1, 17), -1)
console.log('1,105 native/Wasm values agree with reference;', bytes.length, 'bytes, no imports')
