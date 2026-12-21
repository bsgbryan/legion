// SPDX-License-Identifier: MIT OR Apache-2.0
// Only the Blob interface of Bun's file reader is needed by these probes.
declare const Bun: { file(path: string): Blob }

export function equal(actual: number, expected: number, label: string) {
  if (!Object.is(actual, expected)) throw new Error(`${label}: expected ${expected}, got ${actual}`)
}

export async function fixture(binary: string, trace: string, name: string, limit: number) {
  const bytes = await Bun.file(binary).arrayBuffer()
  if (bytes.byteLength >= limit) throw new Error(`${binary}: ${bytes.byteLength} bytes exceeds budget`)
  const module = new WebAssembly.Module(bytes)
  equal(WebAssembly.Module.imports(module).length, 0, `${binary} imports`)
  const functions = WebAssembly.Module.exports(module).filter(e => e.kind === 'function')
  equal(functions.length, 1, `${binary} function exports`)
  if (functions[0].name !== name) throw new Error(`Expected ${name}, found ${functions[0].name}`)
  const run = new WebAssembly.Instance(module).exports[name]
  if (typeof run !== 'function') throw new Error(`Missing function ${name}`)
  const native = (await Bun.file(trace).text()).trim().split('\n').map(Number)
  return { run, native, size: bytes.byteLength }
}
