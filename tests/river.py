# SPDX-License-Identifier: MIT OR Apache-2.0
"""Build disposable river probes from the compiler's six closed selections."""
import os
import re
from pathlib import Path
from subprocess import PIPE, run

out = Path('target/river')
out.mkdir(parents=True, exist_ok=True)
strict = ['-Dwarnings', '-Dmissing_docs']
flags = ['rustc', '--edition=2024', *strict, '-O', '-Cpanic=abort', '-Ccodegen-units=1']
targets = {'native': ['-Dlinker-messages'], 'wasm': ['--target', 'wasm32-unknown-unknown']}
run(['rustc', '-Vv'], check=True)
for target, options in targets.items():
    run([*flags, *options, '--crate-name', 'legion_gameplay', '--crate-type', 'rlib',
         '-Cembed-bitcode=yes', 'crates/gameplay/src/lib.rs', '-o', out / f'lib{target}.rlib'],
        check=True)

for profile in ('full', 'no_attachment', 'curious', 'explorer', 'regular', 'omitted'):
    source = run(['cargo', 'run', '-q', '--locked', '-p', 'legion-compiler', '--example',
                  'river', '--', profile], check=True, stdout=PIPE,
                 env=dict(os.environ, RUSTFLAGS='-Dwarnings -Dmissing_docs -Dlinker-messages',
                          CARGO_TARGET_DIR=str(out / 'cargo'))).stdout
    omitted = profile == 'omitted'
    regular = profile == 'regular'
    curious = regular or profile in ('curious', 'explorer')
    attached = regular or profile in ('full', 'curious')
    flag = 'true' if attached else 'false'
    owner = 'dock::Regular' if regular else 'curiosity::Curious' if curious else 'River'
    alias = f'pub type Captain = legion_gameplay::river::{owner}<{flag}>;'.encode()
    code = [line for line in source.splitlines() if not line.startswith(b'//')]
    if (omitted and source) or (not omitted and code != [alias]):
        raise AssertionError(f'{profile}: unexpected generated selection')
    generated = out / f'{profile}.rs'
    generated.write_bytes(source)
    binary = out / profile
    for target, options in targets.items():
        probe = [*flags, *options, '-Clto=fat', 'tests/river.rs', '--extern',
                 f'legion_gameplay={out}/lib{target}.rlib']
        if curious:
            probe.extend(['--cfg', 'curious'])
        if regular:
            probe.extend(['--cfg', 'regular'])
        if omitted:
            probe.extend(['--cfg', 'omitted'])
        if target == 'wasm':
            probe.extend(['--crate-type', 'cdylib', '-Cstrip=symbols'])
        run([*probe, '-o', binary if target == 'native' else binary.with_suffix('.wasm')],
            env=dict(os.environ, RIVER_SOURCE=str(generated.resolve())), check=True)

    symbols = run(['nm', binary], check=True, stdout=PIPE, text=True).stdout.splitlines()
    for name, expected in [('choose', not omitted), ('learn_attachment', attached), ('deliver', curious),
                           ('conclude_service', regular)]:
        found = any(re.search(r'\s[tT]\s', line) and 'legion_gameplay' in line
                    and (name != 'deliver' or 'curiosity' in line)
                    and (name != 'choose' or 'river' in line) and name in line for line in symbols)
        if found != expected:
            raise AssertionError(f'{profile}: expected linked {name} = {expected}')
    if not omitted:
        print(f'{profile} native benchmark', flush=True)
        run([binary, 'bench'], check=True, timeout=30)

run(['tsc', '--strict', '--noEmit', '--target', 'es2022', '--module', 'esnext',
     '--moduleResolution', 'bundler', 'tests/river.ts'], check=True)
run(['bun', 'tests/river.ts'], check=True, timeout=60)
