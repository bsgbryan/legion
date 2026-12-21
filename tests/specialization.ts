// SPDX-License-Identifier: MIT OR Apache-2.0
// Disposable Phase 28 extension of Legion's tests/fixture.ts harness for tests/specialization.ts.
// ChatGPT agents defined the trace and implemented this oracle from Bryan Maynard's approved
// village direction and Legion contracts. Existing tests approval in PROVENANCE.md; no external code.
export {}
declare const Bun: { file(path: string): Blob }

const builds = {
  empty: [], crystal: ['crystal'], door: ['north'], two_doors: ['north', 'south'],
  potion: ['potion'], smith: ['smith'],
  village: ['crystal', 'north', 'south', 'potion', 'smith'],
  no_smith: ['crystal', 'north', 'south', 'potion'],
  rebalanced: ['crystal', 'north', 'south', 'potion', 'smith'],
} as const
const fields = ['tick', 'health', 'maximum', 'present', 'saved', 'keys1', 'locked1', 'keys2',
  'locked2', 'until', 'gold', 'till', 'durability', 'event count', 'packed events', 'pending turns']
const ticks = 1003
const words = ticks * fields.length
const max = 0xffff_ffff

// Derive post-tick state directly from the input schedule, without replaying the generated rules.
function oracle(parts: readonly string[], amount: number, tick: number) {
  const crystal = parts.includes('crystal')
  const potion = parts.includes('potion')
  const smith = parts.includes('smith')

  const repairs = Math.min(tick, 2)
  const events: number[] = []
  if (tick === 1) {
    if (crystal) events.push(1, 2)
    if (parts.includes('north')) events.push(3)
    if (parts.includes('south')) events.push(4)
  }
  // Tick 2 replaces the first deadline. Tick 502 expires and renews in that order.
  if (potion && (tick === 502 || tick === 1002)) events.push(5)
  if (potion && (tick <= 2 || tick === 502)) events.push(6)
  if (smith && tick <= 2) events.push(7)
  const until = tick === 1 ? 501 : tick < 502 ? 502 : tick < 1002 ? 1002 : 0
  // Up to eight events per u32, earliest event in the low nibble.
  if (events.length > 8 || events.some(id => id < 1 || id > 8)) throw new Error(`invalid events at tick ${tick}`)
  const packed = events.reduce((sum, id, i) => sum + id * 16 ** i, 0)
  return [tick, crystal ? 3 : 0, crystal ? 10 + amount : 0, 0, Number(crystal),
    // Every selected gate spends its only key on tick 1; absent gates also read zero.
    0, 0, 0, 0, potion ? until : 0, smith ? 2 - repairs : 0, smith ? repairs : 0,
    smith ? 70 + 10 * repairs : 0, events.length, packed, pendingTurns(parts)]
}

function pendingTurns(parts: readonly string[]) {
  const rules = parts.length + Number(parts.includes('crystal')) + Number(parts.includes('potion'))
  return Math.max(0, rules - 1)
}

function checkShape(module: WebAssembly.Module, label: string, names = ['probe']) {
  if (WebAssembly.Module.imports(module).length) throw new Error(`${label}: unexpected import`)
  const functions = WebAssembly.Module.exports(module).filter(e => e.kind === 'function')
  if (functions.length !== names.length || names.some(name => !functions.some(e => e.name === name))) {
    throw new Error(`${label}: unexpected function exports: ${functions.map(e => e.name).join(', ')}`)
  }
}

// Linking a Wasm function (not a JS wrapper) checks its exact signature, including the result.
const header = [0, 97, 115, 109, 1, 0, 0, 0, 1, 7, 1, 96, 2, 127, 127, 1, 127]
const probeName = [5, 112, 114, 111, 98, 101]
const signature = new WebAssembly.Module(Uint8Array.from([...header,
  2, 11, 1, 1, 109, ...probeName, 0, 0, // import m.probe: (i32, i32) -> i32
  7, 9, 1, ...probeName, 0, 0]))
const extra = new WebAssembly.Module(Uint8Array.from([...header,
  3, 2, 1, 0, 7, 13, 2, ...probeName, 0, 0, 1, 120, 0, 0, // export probe and x
  10, 6, 1, 4, 0, 32, 0, 11]))
for (const [module, reason] of [[signature, 'unexpected import'], [extra, 'unexpected function exports: probe, x']] as const) {
  try {
    checkShape(module, 'control')
  } catch (error) {
    if (error instanceof Error && error.message === `control: ${reason}`) continue
    throw error
  }
  throw new Error(`accepted negative control: ${reason}`)
}

function equal(actual: number, expected: number, label: string) {
  if (actual !== expected) throw new Error(`${label}: expected ${expected}, got ${actual}`)
}

// Import m.f with the required Wasm type rather than relying on JS function.length.
function hostSignature(unary: boolean) {
  const args = unary ? [1, 127] : [0]
  return new WebAssembly.Module(Uint8Array.from([
    ...header.slice(0, 8), 1, 4 + args.length, 1, 96, ...args, 1, 127,
    2, 7, 1, 1, 109, 1, 102, 0, 0,
  ]))
}
const unary = hostSignature(true)
const nullary = hostSignature(false)

function loadHost(bytes: ArrayBuffer, label: string) {
  const module = new WebAssembly.Module(bytes)
  checkShape(module, label, ['reset', 'submit', 'step', 'read'])
  const exports = new WebAssembly.Instance(module).exports
  function bind(name: string, type = unary) {
    const f = exports[name]
    if (typeof f !== 'function') throw new Error(`${label}: missing ${name}`)
    new WebAssembly.Instance(type, { m: { f } })
    return f
  }
  return { reset: bind('reset'), submit: bind('submit'), step: bind('step', nullary), read: bind('read') }
}

// Wall-clock regression ceiling per build under Bun, including assertions and cooperative pauses.
// Excludes file I/O, compilation, instantiation and the indexed probe; not a board benchmark.
const hostBudgetMs = 1000
async function driveHost(host: ReturnType<typeof loadHost>, label: string, parts: readonly string[], amount: number) {
  const { reset, submit, step, read } = host
  const crystal = parts.includes('crystal')
  const north = parts.includes('north')
  const south = parts.includes('south')
  const drink = parts.includes('potion') ? 16 : 0
  const smith = parts.includes('smith')
  const selected = (crystal ? 1 : 0) | (north ? 2 : 0) | (south ? 4 : 0) | drink | (smith ? 32 | 64 : 0)
  const pending = pendingTurns(parts)
  const start = performance.now()

  async function advance(input: number, expected: number[], context: string) {
    const at = `${label} ${context}`
    equal(submit(input), 1, `${at} submit ${input}`)
    for (let turn = 0; turn <= pending; turn++) {
      const phase = `${at} turn ${turn}`
      // Vary host scheduling without clocks or sleep delays in the simulation.
      if ((expected[0]! + turn) % 3 === 0) await Promise.resolve()
      equal(reset(amount), 0, `${phase} reset during tick`)
      equal(submit(input === 0 ? selected : 0), 0, `${phase} busy`)
      for (let i = 0; i < fields.length; i++) {
        equal(read(i) >>> 0, max, `${phase} partial ${fields[i]}`)
      }
      equal(step(), Number(turn === pending), `${phase} completion`)
    }
    equal(expected.length, fields.length, `${at} width`)
    expected.forEach((word, i) => equal(read(i) >>> 0, word, `${at} ${fields[i]}`))
    equal(step(), 1, `${at} idle`)
    expected.forEach((word, i) => equal(read(i) >>> 0, word, `${at} idle ${fields[i]}`))
  }

  equal(reset(amount), 1, `${label} reset`)
  equal(step(), 1, `${label} initial idle`)
  const supported = selected | (crystal ? 128 | 256 : 0)
  for (const bit of [1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 0x8000_0000]) {
    if ((bit & supported) === 0) equal(submit(bit), 0, `${label} unsupported ${bit}`)
  }
  equal(submit(selected | 8), 0, `${label} mixed unsupported input`)
  equal(read(0) >>> 0, 0, `${label} rejected input advanced tick`)
  for (let tick = 1; tick <= ticks; tick++) {
    const input = tick <= 2 ? selected : tick === 502 ? drink : 0
    await advance(input, oracle(parts, amount, tick), `tick ${tick}`)
  }
  for (const index of [18, max]) equal(read(index) >>> 0, max, `${label} invalid read ${index}`)

  if (crystal) {
    for (const invalid of [0, 101]) {
      equal(reset(invalid), 0, `${label} invalid reset ${invalid}`)
      equal(reset(amount), 1, `${label} recovery after ${invalid}`)
      // Only contact is requested: doors, potion and smith remain untouched.
      const untouched = [Number(north), Number(north), Number(south), Number(south), 0,
        smith ? 2 : 0, 0, smith ? 70 : 0]
      await advance(129, [1, 3, 10, 1, 0, ...untouched, 0, 0, pending], 'no capacity')
      await advance(257, [2, 3, 10 + amount, 0, 1, ...untouched, 1, 1, pending], 'failed sparkle')
      await advance(1, [3, 3, 10 + amount, 0, 1, ...untouched, 0, 0, pending], 'duplicate contact')
    }
  }
  const elapsed = performance.now() - start
  if (elapsed > hostBudgetMs) throw new Error(`${label}: ${elapsed} ms exceeds ${hostBudgetMs} ms host budget`)
  return elapsed
}

let village: Uint8Array | undefined
let villageHost: Uint8Array | undefined
for (const [name, parts] of Object.entries(builds)) {
  const dir = `target/phase28/${name}`
  const amount = name === 'rebalanced' ? 20 : 10
  const bytes = new Uint8Array(await Bun.file(`${dir}/sim.wasm`).arrayBuffer())
  if (bytes.length >= 64 * 1024) throw new Error(`${name}: ${bytes.length} bytes, expected <64 KiB`)
  if (name === 'village') village = bytes
  if (name === 'rebalanced') {
    const baseline = village
    if (!baseline || bytes.length !== baseline.length || bytes.some((b, i) => b !== baseline[i])) {
      throw new Error('rebalanced: executable differs from village')
    }
  }
  const module = new WebAssembly.Module(bytes)
  checkShape(module, name)
  const { probe } = new WebAssembly.Instance(module).exports
  if (typeof probe !== 'function') throw new Error(`${name}: missing probe`)
  new WebAssembly.Instance(signature, { m: { probe } })
  const native = (await Bun.file(`${dir}/native.txt`).text()).split(/\r?\n/)
  if (native.at(-1) === '') native.pop()
  equal(native.length, words, `${name} native word count`)
  for (let tick = 1; tick <= ticks; tick++) {
    const expected = oracle(parts, amount, tick)
    equal(expected.length, fields.length, 'oracle width')
    expected.forEach((word, offset) => {
      const index = (tick - 1) * fields.length + offset
      const label = `${name} tick ${tick} ${fields[offset]}`
      const line = native[index]
      if (line === undefined || !/^\d+$/.test(line) || Number(line) > max) {
        throw new Error(`${label}: invalid native u32 at line ${index + 1}`)
      }
      equal(Number(line), word, `${label} native`)
      equal(probe(index, amount) >>> 0, word, `${label} Wasm`)
    })
  }
  if (parts.some(part => part === 'crystal')) {
    for (const invalid of [0, 101]) {
      equal(probe(0, invalid) >>> 0, max, `${name} probe(0, ${invalid})`)
    }
  }
  for (const index of [words, words + 1, max]) {
    equal(probe(index, amount) >>> 0, max, `${name} probe(${index}, ${amount})`)
  }
  const hostBytes = await Bun.file(`${dir}/host.wasm`).arrayBuffer()
  if (hostBytes.byteLength > 64 * 1024) throw new Error(`${name}: host.wasm exceeds 64 KiB`)
  const hostView = new Uint8Array(hostBytes)
  if (name === 'village') villageHost = hostView
  if (name === 'rebalanced') {
    const baseline = villageHost
    if (!baseline || hostView.length !== baseline.length || hostView.some((b, i) => b !== baseline[i])) {
      throw new Error('rebalanced: host.wasm differs from village')
    }
  }
  const host = loadHost(hostBytes, `${name}/host.wasm`)
  const elapsed = await driveHost(host, `${name}/host.wasm`, parts, amount)
  console.log(`${name}: ${words} words per target, probe ${bytes.length} bytes, host ${hostBytes.byteLength} bytes, host loop ${elapsed.toFixed(2)} ms`)
}
