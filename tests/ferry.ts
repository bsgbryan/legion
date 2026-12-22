// SPDX-License-Identifier: MIT OR Apache-2.0
// Independent WORLD.md oracle, not generated from the Rust transitions.
import { equal } from './fixture'

declare const Bun: {
  file(path: string): Blob
  spawnSync(options: { cmd: string[], stdin: Uint8Array, timeout: number }): {
    exitCode: number, stdout: Uint8Array
  }
}
const folder = 'target/phase29/'
const invoke = (cmd: string[], stdin = new Uint8Array()) => {
  const result = Bun.spawnSync({ cmd, stdin, timeout: 10000 })
  equal(result.exitCode, 0, cmd.join(' '))
  return result.stdout
}

function oracle(flags: number, tick: number, resumedHere = false) {
  const record = new Uint8Array(72)
  record.set([70,69,82,89,1,0,1,0])
  record[23] = 1
  record[24] = tick
  record[32] = 4
  const report = Boolean(flags & 1)
  const repair = Boolean(flags & 2)
  const hold = Boolean(flags & 4)
  if (report && (tick === 10 || tick === 11)) record[40] = 12
  if (report && tick >= 12) record[48] = 12
  record.set([+report, +(tick >= 10 && (!repair || tick === 10)), +(tick >= 10),
    +(report && tick >= 12), +(report && !hold && tick >= 13)], 56)
  if (!resumedHere) {
    if (tick === 10) record.set(report ? [3,1,2,3] : [2,1,2], 64)
    if (tick === 11 && repair) record.set([1,4], 64)
    if (tick === 12 && report) record.set([1,5], 64)
    if (tick === 13 && (hold || report)) record.set([1,hold ? 7 : 6], 64)
  }
  return record
}

function input(flags: number, budget: number, tick: number, save?: Uint8Array) {
  const record = new Uint8Array(68)
  record.set([flags,budget,tick,Number(Boolean(save))])
  if (save) record.set(save.subarray(0,64),4)
  return record
}
function check(actual: Uint8Array, expected: Uint8Array, label: string) {
  equal(actual.length, expected.length, label)
  for (let i = 0; i < expected.length; i++)
    if (actual[i] !== expected[i]) throw new Error(`${label}, byte ${i}: ${actual[i]} != ${expected[i]}`)
}

const contract = await Bun.file('WORLD.md').text()
const vector = contract.match(/```text\n([0-9a-f \n]+)```/)
if (!vector) throw new Error('Missing F29/1 golden vector in WORLD.md')
const golden = Uint8Array.from(vector[1].trim().split(/\s+/), s => Number.parseInt(s,16))
check(golden,oracle(1,11).subarray(0,64),'documented tick 11')

for (const profile of ['full','quiet','silent']) {
  const path = folder + profile
  const full = profile === 'full'
  const symbols = new TextDecoder().decode(invoke(['nm',path])).split('\n')
  for (const [name, present] of [['send_warning',profile !== 'silent'],['project_view',full],
    ['authorize_command',full]] as const) {
    const found = symbols.some(line => /\s[tT]\s/.test(line) && line.includes('legion_gameplay') && line.includes(name))
    equal(+found, +present, `${profile} linked ${name}`)
  }
  const bytes = await Bun.file(path+'.wasm').arrayBuffer()
  if (bytes.byteLength > 16384) throw new Error(`${profile}: Wasm exceeds 16 KiB`)
  const module = new WebAssembly.Module(bytes)
  equal(WebAssembly.Module.imports(module).length,0,'imports')
  const exports = WebAssembly.Module.exports(module)
  for (const item of exports) {
    const expected = { ferry:'function', memory:'memory', __data_end:'global', __heap_base:'global' }
    if (Object.getOwnPropertyDescriptor(expected,item.name)?.value !== item.kind)
      throw new Error(`unexpected export ${item.name}`)
  }
  const probe = new WebAssembly.Instance(module).exports.ferry
  if (typeof probe !== 'function') throw new Error('missing ferry probe')
  const wasm = (record: Uint8Array) => {
    const view = new DataView(record.buffer,record.byteOffset,record.byteLength)
    const words = Array.from({length:8},(_,i) => view.getBigUint64(4+i*8,true))
    const out = new Uint8Array(72)
    const result = new DataView(out.buffer)
    for (let i=0;i<9;i++) result.setBigUint64(i*8,probe(view.getUint32(0,true),i,...words),true)
    return out
  }
  function native(records: Uint8Array[]) {
    const buffer = new Uint8Array(68*records.length)
    records.forEach((record,i) => buffer.set(record,i*68))
    const out = invoke([path],buffer)
    equal(out.length,72*records.length,`${profile} native bytes`)
    return records.map((_,i) => out.subarray(i*72,i*72+72))
  }
  const records: Uint8Array[] = []
  for (let flags=0;flags<8;flags++)
    for (let budget=0;budget<=4;budget++)
      for (let tick=0;tick<=14;tick++) records.push(input(flags,budget,tick))
  const selected = (flags: number) => full ? flags : profile === 'quiet' ? flags & 1 : 0
  const fromNative = native(records)
  const fromWasm = records.map(wasm)
  const reverse: Uint8Array[] = []
  records.forEach((record,i) => {
    const [flags,budget,tick] = record
    const label = `${profile} flags ${flags} budget ${budget} tick ${tick}`
    const expected = oracle(selected(flags),tick)
    check(fromNative[i],expected,`native ${label}`)
    check(fromWasm[i],expected,`Wasm ${label}`)
    for (const end of [tick,tick+1]) {
      if (end > 14) continue
      const restored = oracle(selected(flags),end,end===tick)
      check(wasm(input(flags,budget,end,fromNative[i])),restored,`native→Wasm ${label} to ${end}`)
      reverse.push(input(flags,budget,end,fromWasm[i]))
    }
  })
  native(reverse).forEach((result,i) => {
    const [flags,budget,end] = reverse[i]
    check(result,oracle(selected(flags),end,end===reverse[i][28]),
      `Wasm→native ${profile} flags ${flags} budget ${budget} to ${end}`)
  })
  console.log(`${profile}: ${records.length} boundaries per target, ${reverse.length} restores each way, ${bytes.byteLength} Wasm bytes`)
}
