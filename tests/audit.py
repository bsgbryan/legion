# SPDX-License-Identifier: MIT OR Apache-2.0
"""Check the reviewed file set, origin notices and dependency-free workspace."""
import hashlib
import json
import subprocess
import time
import tomllib
import unittest
from pathlib import Path

DUAL = 'MIT OR Apache-2.0'
INDEX = 'LICENSES/inventory.tsv'
CORE = 'crates/core/Cargo.toml'
TOOLS = 'crates/composition/Cargo.toml'


def entries(text):
    header, *lines = text.splitlines()
    if header != 'path\tgroup\tkind\tsha256':
        raise ValueError('inventory header')
    rows = {}
    for line in lines:
        path, group, kind, digest = line.split('\t')
        if path in rows or group not in {'foundation', 'core', 'composition', 'validation'}:
            raise ValueError('duplicate or unknown group')
        rows[path] = (kind, digest)
    return rows


def audit(files, rows):
    if files.keys() != rows.keys():
        raise ValueError('unreviewed or missing paths')
    for path, data in files.items():
        kind, digest = rows[path]
        if path in ('LICENSE-MIT', 'LICENSE-APACHE', 'THIRD_PARTY.md'):
            expected = 'notice'
            actual = hashlib.sha256(data).hexdigest()
        elif path == 'Makefile' or path.endswith(('.rs', '.py', '.ts', '.legion')):
            expected = DUAL
            text = data.decode()
            prefix = '#' if path == 'Makefile' or path.endswith(('.py', '.legion')) else '//'
            if text.splitlines()[:1] != [f'{prefix} SPDX-License-Identifier: {DUAL}']:
                raise ValueError('source grant: ' + path)
            credits = [s for s in text.splitlines() if s.startswith(('// Adapted', '// Copyright', '# Copyright'))]
            actual = hashlib.sha256('\n'.join(credits).encode()).hexdigest() if credits else '-'
        elif path in (INDEX, '.gitignore', 'Cargo.lock', 'Cargo.toml', CORE, TOOLS,
                      'crates/composition/examples/village/Game.lock') or path.endswith('.md'):
            expected, actual = 'document' if path.endswith('.md') else 'metadata', '-'
        else:
            raise ValueError('unknown file: ' + path)
        if (kind, digest) != (expected, actual):
            raise ValueError('notice or terms drift: ' + path)
    root = tomllib.loads(files['Cargo.toml'].decode())['workspace']
    packages = [(CORE, 'bsgbryan-legion', 'legion'), (TOOLS, 'legion-composition', 'legion_composition')]
    lock = tomllib.loads(files['Cargo.lock'].decode())
    if (root['members'] != ['crates/core', 'crates/composition'] or 'dependencies' in root
            or lock['package'] != [{'name': name, 'version': root['package']['version']} for _, name, _ in packages]):
        raise ValueError('package boundary')
    for path, name, lib in packages:
        manifest = tomllib.loads(files[path].decode())
        if manifest != {'package': {'name': name, 'license': DUAL, 'publish': False,
                                   'version': {'workspace': True}, 'edition': {'workspace': True}},
                        'lib': {'name': lib}}:
            raise ValueError('package boundary')


class Review(unittest.TestCase):
    def setUp(self):
        paths = subprocess.check_output(['git', 'ls-files', '-z', '--cached', '--others', '--exclude-standard'],
                                        timeout=5).decode().split('\0')
        self.files = {p: Path(p).read_bytes() for p in paths if p}
        self.rows = entries(self.files[INDEX].decode())

    def test_checkout(self):
        start = time.monotonic()
        audit(self.files, self.rows)
        self.assertLess(time.monotonic() - start, 5)

    def test_changes(self):
        for path, bad, message in [('LICENSE-MIT', b'edited', 'notice'), ('tests/probe.rs', b'', 'source grant'),
                                   ('crates/core/src/lib.rs', self.files['crates/core/src/lib.rs'].replace(b'Adapted', b'Changed'), 'notice'),
                                   (CORE, self.files[CORE].replace(DUAL.encode(), b'MIT'), 'package'),
                                   ('Cargo.lock', self.files['Cargo.lock'] + b'[[package]]\nname="other"', 'package')]:
            with self.subTest(path=path), self.assertRaisesRegex(ValueError, message):
                audit({**self.files, path: bad}, self.rows)

    def test_village_terms(self):
        base = 'crates/composition/examples/village/'
        for name in ('Game.legion', 'scene.legion'):
            with self.assertRaisesRegex(ValueError, 'source grant'):
                audit({**self.files, base + name: b''}, self.rows)
        self.assertEqual(self.rows[base + 'Game.lock'], ('metadata', '-'))

    def test_resolved_dependencies(self):
        graph = json.loads(subprocess.check_output(
            ['cargo', 'metadata', '--offline', '--locked', '--format-version', '1'], timeout=10))
        self.assertCountEqual([p['name'] for p in graph['packages']], ['bsgbryan-legion', 'legion-composition'])
        for node in graph['resolve']['nodes']:
            self.assertEqual(node['deps'], [], node['id'])

    def test_tooling_boundary(self):
        for bad in [self.files[TOOLS].replace(DUAL.encode(), b'MIT'),
                    self.files[TOOLS] + b'[dependencies]\nother="1"', self.files[CORE]]:
            with self.assertRaisesRegex(ValueError, 'package boundary'):
                audit({**self.files, TOOLS: bad}, self.rows)
        audit(self.files, self.rows)

    def test_stress_recovery(self):
        with self.assertRaisesRegex(ValueError, 'unreviewed'):
            audit({**self.files, **{str(i): b'' for i in range(10000)}}, self.rows)
        audit(self.files, self.rows)


if __name__ == '__main__':
    unittest.main()
