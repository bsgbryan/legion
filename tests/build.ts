// SPDX-License-Identifier: MIT OR Apache-2.0
import { equal, fixture } from './fixture'

const { run, native, size } = await fixture('target/build.wasm', 'target/build.txt', 'build_byte', 384 * 1024)
// Independently authored LG26 v1 fixture. All nonzero multibyte fields except
// total length and the last directory offset fit in a single low byte.
const bytes = new Uint8Array(264)
const view = new DataView(bytes.buffer)
bytes.set([76, 71, 50, 54, 1])
view.setUint32(8, bytes.length, true)
bytes[12] = 4
bytes[31] = 3
const directory = [1, 80, 20, 2, 100, 112, 3, 212, 48, 4, 260, 4]
directory.forEach((word, i) => view.setUint32(32 + i * 4, word, true))
bytes[80] = 60
bytes[100] = 2
bytes[119] = 1
bytes[135] = 11
bytes[151] = 21
bytes[171] = 2
bytes[187] = 12
bytes[203] = 22
bytes[204] = 1 // dependency on dense slot zero
bytes[212] = 1
bytes[231] = 4
bytes[248] = 1 // instance uses dense slot one
const id = (n: number) => n.toString(16).padStart(32, '0')
const lock = `package ${id(1)} ${id(11)} ${id(21)}\nroot ${id(2)} ${id(12)} ${id(22)} ${id(1)}\n`
const expected = [...bytes, ...new TextEncoder().encode(lock)]
equal(native.length, expected.length, 'manifest and lock length')
for (const [i, byte] of expected.entries()) {
  equal(native[i], byte, `native byte ${i}`)
  equal(run(i), byte, `Wasm byte ${i}`)
}
equal(run(expected.length), 256, 'no trailing bytes')
equal(run(-1), 256, 'invalid index')
console.log(expected.length, 'manifest and lock bytes match independently on native/Wasm;', size, 'fixture bytes')
