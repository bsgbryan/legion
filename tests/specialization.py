# SPDX-License-Identifier: MIT OR Apache-2.0
"""Phase 28: run only after the trusted specialize example in a clean Legion tree.

The fixed fixtures are executable Rust, not user inputs. Source checks are
specialization evidence, not a sandbox or authorization to run arbitrary code.
"""

import platform
import re
import shutil
import subprocess
import tempfile
from pathlib import Path
from time import perf_counter

ROOT = Path('target/phase28')
GAMEPLAY = Path('crates/gameplay/src/lib.rs')
ARM = 'aarch64-unknown-none-softfloat'
WASM = 'wasm32-unknown-unknown'
TARGETS = ('native', ARM, WASM)
COUNT = 1003 * 16
ALL = {'collect', 'unlock', 'expire', 'drink', 'repair'}
CASES = {
    'empty': set(),
    'crystal': {'collect'},
    'door': {'unlock'},
    'two_doors': {'unlock'},
    'potion': {'expire', 'drink'},
    'smith': {'repair'},
    'village': ALL,
    'no_smith': ALL - {'repair'},
    'rebalanced': ALL,
}
# Absolute regression ceilings in bytes, including host std and rlib bitcode.
LIMITS = {'native': 2 * 1024**2, ARM: 512 * 1024, WASM: 64 * 1024}

NATIVE_SOURCE = '''// SPDX-License-Identifier: MIT OR Apache-2.0
//! Hosted specialization trace.
fn main() {
  let amount: u32 = std::env::args().nth(1).unwrap().parse().unwrap();
  let mut sim = simulation::Simulation::new(amount).unwrap();
  let start = std::time::Instant::now();
  for _ in 0..100_000 {
    assert!(sim.submit(std::hint::black_box(0)));
    while !sim.step() {}
    std::hint::black_box(&sim);
  }
  let elapsed = start.elapsed();
  assert_eq!(sim.read(0), Some(100_000));
  eprintln!("100k native idle-input ticks: {elapsed:?}");
  assert!(elapsed < std::time::Duration::from_secs(1));
  for index in 0..1003 * 16 {
    println!("{}", simulation::probe(index, amount));
  }
}
'''
WASM_SOURCE = '''// SPDX-License-Identifier: MIT OR Apache-2.0
//! Freestanding specialization trace.
#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
  core::arch::wasm32::unreachable()
}

/// Return one logical trace word.
#[unsafe(no_mangle)]
pub extern "C" fn probe(index: u32, amount: u32) -> u32 {
  simulation::probe(index, amount)
}
'''


HOST_SOURCE = '''// SPDX-License-Identifier: MIT OR Apache-2.0
//! Stateful host-driven verification, separate from the stateless probe.
use simulation::Simulation;
use std::cell::RefCell;

thread_local! {
  static STATE: RefCell<Option<Simulation>> = const { RefCell::new(None) };
}

/// Install valid content without disturbing an existing simulation on failure.
#[unsafe(no_mangle)]
pub extern "C" fn reset(amount: u32) -> u32 {
  let Some(sim) = Simulation::new(amount) else { return 0; };
  STATE.with_borrow_mut(|state| {
    if state.as_ref().is_some_and(|old| old.read(0).is_none()) { return 0; }
    *state = Some(sim);
    1
  })
}

/// Return one if the input was accepted.
#[unsafe(no_mangle)]
pub extern "C" fn submit(input: u32) -> u32 {
  STATE.with_borrow_mut(|state| u32::from(state.as_mut().is_some_and(|sim| sim.submit(input))))
}

/// Advance one turn and return one only when complete.
#[unsafe(no_mangle)]
pub extern "C" fn step() -> u32 {
  STATE.with_borrow_mut(|state| u32::from(state.as_mut().is_some_and(Simulation::step)))
}

/// Read a completed word or the unavailable sentinel.
#[unsafe(no_mangle)]
pub extern "C" fn read(index: u32) -> u32 {
  STATE.with_borrow(|state| state.as_ref().and_then(|sim| sim.read(index)).unwrap_or(u32::MAX))
}
'''


def compile_rust(target, source, output, name, kind, *dependencies, unwind=False):
    flags = ['rustc', '--edition=2024', '-Dwarnings', '-Dmissing_docs', '-O',
             '-Cpanic=unwind' if unwind else '-Cpanic=abort', '-Ccodegen-units=1',
             '-Csymbol-mangling-version=v0', '--crate-name', name]
    flags += ['--test'] if kind == 'test' else ['--crate-type', kind]
    flags += ['-Dlinker-messages'] if target == 'native' else ['--target', target]
    if kind == 'rlib':
        flags.append('-Cembed-bitcode=yes')
    elif kind != 'test':
        flags += ['-Clto=fat', '-Cstrip=symbols' if target == WASM else '-Cstrip=none']
    subprocess.run([*flags, *dependencies, source, '-o', output], check=True, timeout=60)


def check_selection(label, actual, expected):
    if actual != expected:
        raise AssertionError(f'{label}: missing {sorted(expected - actual)}, '
                             f'unexpected {sorted(actual - expected)}')


def check_source(source, expected):
    text = source.read_text(encoding='utf-8')
    code = re.sub(r'//[^\n]*|/\*.*?\*/', '', text, flags=re.DOTALL)
    if not expected and re.search(r'\blegion_gameplay\b', code):
        raise AssertionError(f'{source}: empty simulation references gameplay')
    calls = set(re.findall(r'\b(\w+)\s*::\s*(\w+)\s*\(', code))
    aliases = {'legion_gameplay'} | set(re.findall(r'\blegion_gameplay\s+as\s+(\w+)', code))
    check_selection(str(source), {fn for mod, fn in calls if mod in aliases} & ALL, expected)
    for omitted in ALL - expected:
        if re.search(rf'\b{omitted}\b', code):
            raise AssertionError(f'{source}: omitted identifier {omitted}')


def check_linked(binary, expected):
    # Keep local text symbols: fat LTO can internalize the noinline functions.
    listing = subprocess.check_output(['nm', binary], text=True, timeout=10)
    gameplay = [line for line in listing.splitlines()
                if re.search(r'\s[tT]\s', line) and '15legion_gameplay' in line]
    if not expected and gameplay:
        raise AssertionError(f'{binary}: unexpected gameplay text: {gameplay}')
    # Rust v0 encodes the byte length before each identifier, on ELF and Mach-O.
    actual = {fn for fn in ALL if any(f'{len(fn)}{fn}' in line for line in gameplay)}
    check_selection(str(binary), actual, expected)
    if expected == ALL:
        # A real linked village must fail the no-smith contract specifically.
        try:
            check_selection('negative control', actual, CASES['no_smith'])
        except AssertionError as error:
            if "missing [], unexpected ['repair']" not in str(error):
                raise
        else:
            raise AssertionError('negative control accepted an extra repair symbol')
    return actual


def read_amount(case):
    path = ROOT / case / 'content.txt'
    amount = path.read_bytes().removesuffix(b'\n')
    expected = 20 if case == 'rebalanced' else 10 if 'collect' in CASES[case] else 0
    if amount != str(expected).encode('ascii'):
        raise AssertionError(f'{path}: expected decimal {expected}, got {amount!r}')
    return amount.decode('ascii')


def build_case(work, case, expected):
    folder = ROOT / case
    source = folder / 'simulation.rs'
    amount = read_amount(case)
    check_source(source, expected)
    tests = work / 'simulation_tests'
    test_deps = ['--extern', f'legion_gameplay={work / "libgameplay_test.rlib"}'] if expected else []
    compile_rust('native', source, tests, 'simulation', 'test', *test_deps, unwind=True)
    subprocess.run([tests, '--test-threads=1'], check=True, timeout=15)
    start = perf_counter()
    artifacts = {}
    for target in TARGETS:
        deps = work / target
        simulation = deps / 'libsimulation.rlib'
        extern = ['--extern', f'legion_gameplay={deps / "liblegion_gameplay.rlib"}'] if expected else []
        compile_rust(target, source, simulation, 'simulation', 'rlib', *extern)
        artifact = simulation
        link = ['-L', f'dependency={deps}', '--extern', f'simulation={simulation}']
        if target != ARM:
            native = target == 'native'
            artifact = work / ('native_probe' if native else 'sim.wasm')
            compile_rust(target, work / ('native.rs' if native else 'wasm.rs'), artifact,
                         'trace', 'bin' if native else 'cdylib', *link)
        size = artifact.stat().st_size
        if not 0 < size <= LIMITS[target]:
            raise AssertionError(f'{case}/{target}: {size} bytes outside 1..{LIMITS[target]}')
        artifacts[target] = artifact
        if target == WASM:
            host = work / 'host.wasm'
            compile_rust(WASM, work / 'host.rs', host, 'host', 'cdylib', *link)
            size = host.stat().st_size
            if not 0 < size <= LIMITS[WASM]:
                raise AssertionError(f'{case}/host.wasm: {size} bytes outside 1..{LIMITS[WASM]}')
            artifacts['host'] = host
    build = perf_counter() - start
    binary = artifacts['native']
    symbols = check_linked(binary, expected)
    start = perf_counter()
    trace = subprocess.check_output([binary, amount], timeout=5)
    elapsed = perf_counter() - start
    if trace.count(b'\n') != COUNT or not trace.endswith(b'\n') or any(
            not word.isdigit() or len(word) > 10 or int(word) > 0xffffffff
            for word in trace.split(b'\n')[:-1]):
        raise AssertionError(f'{case}: expected {COUNT} newline-terminated u32 words')
    sizes = [path.stat().st_size for path in artifacts.values()]
    (work / 'native/libsimulation.rlib').replace(folder / 'native.rlib')
    for target in ('native', ARM):
        name = 'native_gameplay.rlib' if target == 'native' else 'liblegion_gameplay.rlib'
        destination = folder / name
        if expected:
            shutil.copyfile(work / target / 'liblegion_gameplay.rlib', work / name)
            (work / name).replace(destination)
        else:
            destination.unlink(missing_ok=True)
    for path in artifacts.values():
        path.replace(folder / path.name)
    (work / 'native.txt').write_bytes(trace)
    (work / 'native.txt').replace(folder / 'native.txt')
    print(f'{case}: build={build:.3f}s native+stdout={elapsed:.4f}s '
          f'native/arm-rlib/wasm/host bytes={sizes}', flush=True)
    return symbols


def main():
    inputs = [ROOT / case / name for case in CASES for name in ('simulation.rs', 'content.txt')]
    for path in (ROOT, GAMEPLAY, *inputs):
        if path.resolve(strict=True) != path.absolute():
            raise ValueError(f'refusing redirected fixture path: {path}')
    # Run the trusted generator again. Identical results should not touch reviewed outputs.
    reports = [ROOT / case / name for case in CASES for name in ('selection.report', 'memory.report')]
    manifests = [ROOT / case / 'requirements.lg26' for case in CASES if case != 'empty']

    def snapshot():
        return {p: (p.stat().st_ino, p.stat().st_mtime_ns, p.read_bytes()) for p in inputs + reports + manifests}

    before = snapshot()
    subprocess.run(['target/debug/examples/specialize'], check=True, timeout=15)
    if snapshot() != before:
        raise AssertionError('non-deterministic output or unchanged fixture rewritten')
    print(platform.system(), platform.machine(), subprocess.check_output(
        ['rustc', '-V'], text=True, timeout=10).strip(), flush=True)
    with tempfile.TemporaryDirectory(dir=ROOT) as directory:
        work = Path(directory)
        (work / 'native.rs').write_text(NATIVE_SOURCE, encoding='utf-8')
        (work / 'wasm.rs').write_text(WASM_SOURCE, encoding='utf-8')
        (work / 'host.rs').write_text(HOST_SOURCE, encoding='utf-8')
        start = perf_counter()
        for target in TARGETS:
            deps = work / target
            deps.mkdir()
            compile_rust(target, GAMEPLAY, deps / 'liblegion_gameplay.rlib', 'legion_gameplay', 'rlib')
        print(f'gameplay (three targets) build={perf_counter() - start:.3f}s', flush=True)
        # The native test harness cannot link a dependency built with panic=abort.
        compile_rust('native', GAMEPLAY, work / 'libgameplay_test.rlib',
                     'legion_gameplay', 'rlib', unwind=True)
        symbols = {case: build_case(work, case, expected) for case, expected in CASES.items()}
        # Compare code selection, not linker metadata or content-dependent traces.
        check_selection('rebalanced vs village', symbols['rebalanced'], symbols['village'])
        if (ROOT / 'village/requirements.lg26').read_bytes() == (ROOT / 'rebalanced/requirements.lg26').read_bytes():
            raise AssertionError('rebalanced: expected distinct replay requirements')
        if (ROOT / 'village/simulation.rs').read_bytes() != (ROOT / 'rebalanced/simulation.rs').read_bytes():
            raise AssertionError('rebalanced: content-only change altered village simulation.rs bytes')


if __name__ == '__main__':
    main()
