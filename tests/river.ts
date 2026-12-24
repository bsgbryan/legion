// SPDX-License-Identifier: MIT OR Apache-2.0
// Independent voyage predictions, not a second implementation of the captain.
import { equal } from './fixture'

declare const Bun: {
  file(path: string): Blob
  spawnSync(options: { cmd: string[], stdin: Uint8Array, timeout: number }): {
    exitCode: number, stdout: Uint8Array
  }
}

type Boundary = [position: number, target: number, ...events: number[]]
const dock: Boundary = [0, 0]
function voyage(target: number, release: number, arrival: number): Boundary[] {
  return [[0, target, 1], [release, target, 2], [release, target, 3],
    [arrival, target, 4], [0, 0, 5, 6], dock]
}
function vectors(full: boolean, curious: boolean): Boundary[][] {
  const willow = voyage(1, 4, 1)
  // The new current is a surprise on the second trip. Only after landing at 3
  // can the full captain deliberately release at 5 to get back to Willow.
  const changed = full ? [...voyage(1, 4, 3), ...voyage(1, 5, 1)] : voyage(2, 5, 1)
  const nights = [...willow, ...changed]
  const reach = voyage(2, 5, 2)
  const masked = voyage(2, 5, 2)
  masked[4] = [0, 0, 6]
  const cases: Boundary[][] = [nights, [dock, dock, dock, ...nights],
    [...willow, ...voyage(2, 5, 2), ...voyage(3, 6, 3), dock, dock, dock, dock, dock, dock],
    [...reach, ...(full ? reach : willow)], [...masked, ...willow],
    [[0, 1, 1], [0, 0, 7], dock, dock, dock, dock],
    [...masked, ...willow], // Listening through the observation.
    [...reach, ...(full ? reach : willow)], // Speech ends just before it.
    [...reach, ...(full ? reach : willow)]] // Audible, no agreement.
  if (curious) cases.push(
    [...masked, ...reach], // Investigate and see the light.
    [...masked, ...willow], // The account goes unheard.
    [...masked, ...voyage(3, 6, 3)], // A different claim moves the trip.
    [...masked, ...reach, ...reach], // Cloudy darkness leaves a question.
    [...masked, ...reach], // Clear darkness answers without affection.
  )
  return cases
}

function check(actual: Uint8Array, expected: Uint8Array, label: string) {
  equal(actual.length, expected.length, `${label} length`)
  for (let i = 0; i < expected.length; i++)
    if (actual[i] !== expected[i]) equal(actual[i], expected[i], `${label} byte ${i}`)
}
let size = 80
function input(weather: number, budget: number, end: number, start = 0, save?: Uint8Array) {
  const record = new Uint8Array(size + 4)
  record.set([weather, budget, end, start])
  if (save) record.set(save.subarray(0, size), 4)
  return record
}
function native(path: string, records: Uint8Array[]) {
  const stride = size + 8
  const stdin = new Uint8Array(records.length * (size + 4))
  records.forEach((record, i) => stdin.set(record, i * (size + 4)))
  const result = Bun.spawnSync({ cmd: [path], stdin, timeout: 10000 })
  equal(result.exitCode, 0, path)
  equal(result.stdout.length, records.length * stride, `${path} output`)
  return records.map((_, i) => result.stdout.subarray(i * stride, (i + 1) * stride))
}

for (const profile of ['full', 'no_attachment', 'curious', 'explorer', 'regular', 'omitted']) {
  const regular = profile === 'regular'
  const curious = regular || profile === 'curious' || profile === 'explorer'
  const attached = regular || profile === 'full' || profile === 'curious'
  size = regular ? 136 : curious ? 104 : 80
  const path = `target/river/${profile}`
  const bytes = await Bun.file(`${path}.wasm`).arrayBuffer()
  if (bytes.byteLength > 32768) throw new Error(`${profile}: Wasm exceeds 32 KiB`)
  const module = new WebAssembly.Module(bytes)
  equal(WebAssembly.Module.imports(module).length, 0, `${profile} imports`)
  const allowed = new Map([['river', 'function'], ['memory', 'memory'],
    ['__data_end', 'global'], ['__heap_base', 'global']])
  for (const item of WebAssembly.Module.exports(module))
    if (allowed.get(item.name) !== item.kind) throw new Error(`${profile}: unexpected export ${item.name}`)
  const probe = new WebAssembly.Instance(module).exports.river
  if (typeof probe !== 'function') throw new Error(`${profile}: missing river probe`)
  const wasm = (record: Uint8Array) => {
    const view = new DataView(record.buffer, record.byteOffset, record.byteLength)
    const words = Array.from({ length: size / 8 }, (_, i) => view.getBigUint64(4 + i * 8, true))
    const out = new Uint8Array(size + 8)
    const result = new DataView(out.buffer)
    for (let i = 0; i < size / 8 + 1; i++) result.setBigUint64(i * 8, probe(view.getUint32(0, true), i, ...words), true)
    return out
  }
  if (profile === 'omitted') {
    const request = input(0, 1, 8)
    check(native(path, [request])[0], new Uint8Array(size + 8), 'native omitted')
    check(wasm(request), new Uint8Array(size + 8), 'Wasm omitted')
    console.log(`omitted: no captain output, ${bytes.byteLength} Wasm bytes`)
    continue
  }

  let boundaries = 0
  let restores = 0
  const scenarios = vectors(attached, curious)
  if (regular) for (let i = 0; i < 9; i++) scenarios.push(Array<Boundary>(12).fill(dock))
  for (const [weather, expected] of scenarios.entries()) {
    const baseline = native(path, expected.map((_, i) => input(weather, 8, i + 1)))
    for (const budget of [1, 2, 3, 4, 0, 8]) {
      const requests = expected.map((_, i) => input(weather, budget, i + 1))
      const local = native(path, requests)
      const remote = requests.map(wasm)
      const reverse: Uint8Array[] = []
      const label = `${profile} weather ${weather} allowance ${budget}`
      expected.forEach(([position, target, ...events], i) => {
        const tick = i + 1
        const at = `${label} tick ${tick}`
        const clock = new Uint8Array(8)
        new DataView(clock.buffer).setBigUint64(0, BigInt(tick), true)
        check(local[i].subarray(21, 29), clock, `${at} clock`)
        equal(local[i][29], position, `${at} position`)
        equal(local[i][30], target, `${at} target`)
        check(local[i].subarray(size), Uint8Array.of(events.length, ...events, ...Array(7 - events.length).fill(0)), `${at} trace`)
        if (weather === 6 && tick <= 6)
          check(local[i].subarray(33, 75), new Uint8Array(42), `${at} no incidental learning`)
        if (curious) {
          const slot = new Uint8Array(24)
          if (weather >= 9 && weather <= 13 && tick >= 5) {
            slot[8] = 5 // Even a retired claim cannot be replayed.
            const finished = weather === 10 ? 6 : weather === 12 ? 17 : 11
            if (tick < finished) {
              slot.set([tick === 5 ? 1 : tick === 6 ? 2 : 3, 7, weather === 11 ? 3 : 2])
              slot[16] = 6
            }
            if (tick < 11) check(local[i].subarray(33, 75), new Uint8Array(42), `${at} no borrowed experience`)
            const enjoyed = (weather === 9 && tick >= 11) || (weather === 12 && tick >= 17)
            equal(local[i][37], enjoyed && attached ? 2 : 0, `${at} personal attachment`)
          }
          check(local[i].subarray(80, 104), slot, `${at} account`)
        }
        if (regular) {
          const suffix = new Uint8Array(32)
          if (weather >= 14) {
            // Hand predictions: last sighting, support, coverage flags and result.
            const first = [[0,0,1,0],[2,0,5,0],[2,1,0,1],[2,1,1,0],[5,1,5,0],[5,2,0,1]]
            const watched = [[5,2,1,0],[5,2,1,0],[5,1,0,2]]
            const gap = [[5,2,1,0],[5,2,3,0],[5,2,0,3]]
            const away = [[5,2,3,0],[5,2,3,0],[5,2,0,3]]
            const late = [[5,2,1,0],[5,2,1,0],[9,3,0,1]]
            const interrupted = [[7,2,5,0],[7,2,5,0],[7,3,0,1]]
            const third = [watched,gap,gap,gap,away,watched,late,interrupted,away][weather-14]
            const [last, strength] = third[2]
            const fourth = [[last,strength,1,0],[11,strength,5,0],[11,Math.min(3,strength+1),0,1]]
            const [seen, support, flags, outcome] = [...first,...third,...fourth][i]
            if (seen) suffix[0] = 1
            suffix[8] = seen
            if (third === watched && tick >= 9) suffix[16] = 9
            suffix.set([support, flags, outcome], 24)
          }
          check(local[i].subarray(104,136), suffix, `${at} service`)
        }
        check(local[i], baseline[i], `${at} native scheduling`)
        check(remote[i], baseline[i], `${at} Wasm`)
        boundaries++
        // Compare every suffix boundary, not just a final dock that could hide a lost commitment.
        for (let end = tick + 1; end <= expected.length; end++) {
          check(wasm(input(weather, budget, end, tick, local[i])), baseline[end - 1],
            `${at} native→Wasm to ${end}`)
          reverse.push(input(weather, budget, end, tick, remote[i]))
        }
      })
      native(path, reverse).forEach((out, i) => {
        const [, , end, start] = reverse[i]
        check(out, baseline[end - 1], `${label} Wasm→native ${start} to ${end}`)
      })
      restores += reverse.length
    }
  }
  console.log(`${profile}: ${boundaries} boundaries per target, ${restores} restores each way, ${bytes.byteLength} Wasm bytes`)
}
