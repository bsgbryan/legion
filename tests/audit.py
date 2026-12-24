# SPDX-License-Identifier: MIT OR Apache-2.0
"""Check the reviewed file set, origin notices and local-only workspace graph."""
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
AUTHORING = 'crates/authoring/Cargo.toml'
CLI = 'crates/cli/Cargo.toml'
VERSION = '0.11.0'
PACKAGES = {
    'bsgbryan-legion': CORE,
    'legion-composition': TOOLS,
    'legion-authoring': AUTHORING,
    'legion-cli': CLI,
    'legion-compiler': 'crates/compiler/Cargo.toml',
    'legion-gameplay': 'crates/gameplay/Cargo.toml',
}
EDGES = {
    'legion-authoring': ('legion-composition',),
    'legion-cli': ('legion-authoring', 'legion-compiler'),
    'legion-compiler': ('legion-authoring',),
}


def entries(text):
    header, *lines = text.splitlines()
    if header != 'path\tgroup\tkind\tsha256':
        raise ValueError('inventory header')
    rows = {}
    for line in lines:
        path, group, kind, digest = line.split('\t')
        if path in rows or group not in {'foundation', 'core', 'composition', 'authoring', 'validation', 'compiler', 'gameplay'}:
            raise ValueError('duplicate or unknown group')
        if path.startswith(('crates/authoring/', 'crates/cli/')) and group != 'authoring':
            raise ValueError('authoring group: ' + path)
        for owner in ('compiler', 'gameplay'):
            if path.startswith(f'crates/{owner}/') and group != owner:
                raise ValueError('specialization group: ' + path)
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
        elif path in (INDEX, '.gitignore', 'Cargo.lock', 'Cargo.toml', *PACKAGES.values(),
                      'crates/composition/examples/village/Game.lock') or path.endswith('.md'):
            expected, actual = 'document' if path.endswith('.md') else 'metadata', '-'
        else:
            raise ValueError('unknown file: ' + path)
        if (kind, digest) != (expected, actual):
            raise ValueError('notice or terms drift: ' + path)
    check_toml(files, 'Cargo.toml', {
        'workspace': {'resolver': '3', 'members': [str(Path(p).parent) for p in PACKAGES.values()],
                      'package': {'version': VERSION, 'edition': '2024'}},
        'profile': {'release': {'lto': True, 'codegen-units': 1, 'panic': 'abort'}},
    })
    targets = {
        CORE: {'lib': {'name': 'legion'}},
        TOOLS: {'lib': {'name': 'legion_composition'}},
        CLI: {'bin': [{'name': 'legion', 'path': 'src/main.rs'}]},
    }
    locked = []
    for name, path in sorted(PACKAGES.items()):
        manifest = {'package': {'name': name, 'license': DUAL, 'publish': False,
                                'version': {'workspace': True}, 'edition': {'workspace': True}},
                    **targets.get(path, {})}
        record: dict[str, str | list[str]] = {'name': name, 'version': VERSION}
        if deps := EDGES.get(name):
            manifest['dependencies'] = {
                dep: {'path': '../' + Path(PACKAGES[dep]).parent.name} for dep in deps
            }
            record['dependencies'] = sorted(deps)
        check_toml(files, path, manifest)
        locked.append(record)
    check_toml(files, 'Cargo.lock', {'version': 4, 'package': locked})


def check_toml(files, path, expected):
    try:
        actual = tomllib.loads(files[path].decode())
    except (KeyError, ValueError) as error:
        raise ValueError('package boundary: ' + path) from error
    # Python equality alone treats TOML booleans as integers (e.g. publish = 0).
    if actual != expected or json.dumps(actual, sort_keys=True) != json.dumps(expected, sort_keys=True):
        raise ValueError('package boundary: ' + path)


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

    def metadata(self):
        return json.loads(subprocess.check_output(
            ['cargo', 'metadata', '--offline', '--locked', '--format-version', '1'], timeout=10))

    def test_resolved_dependencies(self):
        self.check_graph(self.metadata())

    def check_graph(self, graph):
        self.assertCountEqual([p['name'] for p in graph['packages']], PACKAGES.keys())
        ids = {p['name']: p['id'] for p in graph['packages']}
        self.assertEqual(len(set(ids.values())), len(PACKAGES))
        self.assertCountEqual(graph['workspace_members'], ids.values())
        nodes = graph['resolve']['nodes']
        self.assertCountEqual([node['id'] for node in nodes], ids.values())
        by_id = {node['id']: node for node in nodes}
        for package in graph['packages']:
            name = package['name']
            self.assertEqual(package['version'], VERSION, name)
            self.assertIsNone(package['source'], name)
            self.assertEqual(package['manifest_path'], str(Path(PACKAGES[name]).resolve()))
            deps = EDGES.get(name, ())
            self.assertCountEqual([d['name'] for d in package['dependencies']], deps, name)
            for declared in package['dependencies']:
                dep = declared['name']
                self.assertEqual(declared['path'], str(Path(PACKAGES[dep]).resolve().parent))
                for key in ('source', 'registry', 'kind', 'target', 'rename'):
                    self.assertIsNone(declared[key], key)
                self.assertIs(declared['optional'], False)
                self.assertIs(declared['uses_default_features'], True)
                self.assertEqual(declared['features'], [])
                self.assertEqual(declared['req'], '*')
            node = by_id[ids[name]]
            self.assertCountEqual(node['dependencies'], [ids[dep] for dep in deps], name)
            self.assertCountEqual(node['deps'], [
                {'name': dep.replace('-', '_'), 'pkg': ids[dep],
                 'dep_kinds': [{'kind': None, 'target': None}]} for dep in deps
            ], name)

    def test_graph_changes(self):
        graph = self.metadata()
        self.check_graph(graph)
        cli = next(p for p in graph['packages'] if p['name'] == 'legion-cli')
        node = next(n for n in graph['resolve']['nodes'] if n['id'] == cli['id'])
        for edges in (cli['dependencies'], node['dependencies'], node['deps']):
            edges.reverse()
            self.check_graph(graph)
            original = edges.copy()
            for bad in (original[:1], original * 2, [original[0]] * 2):
                with self.subTest(edges=bad), self.assertRaises(AssertionError):
                    edges[:] = bad
                    self.check_graph(graph)
            edges[:] = original
        compiler = next(d for d in cli['dependencies'] if d['name'] == 'legion-compiler')
        resolved = next(d for d in node['deps'] if d['name'] == 'legion_compiler')
        for edge, key, bad in [
            (compiler, 'path', str(Path(AUTHORING).resolve().parent)),
            (compiler, 'optional', True), (compiler, 'rename', 'other'),
            (compiler, 'kind', 'build'), (compiler, 'features', ['other']),
            (resolved, 'pkg', cli['id']), (resolved, 'name', 'other'),
            (resolved, 'dep_kinds', [{'kind': 'dev', 'target': None}]),
        ]:
            original = edge[key]
            edge[key] = bad
            with self.subTest(key=key), self.assertRaises(AssertionError):
                self.check_graph(graph)
            edge[key] = original

    def test_authoring_inventory(self):
        for path in (AUTHORING, CLI):
            self.assertEqual(self.rows[path], ('metadata', '-'))
            with self.assertRaisesRegex(ValueError, 'authoring group'):
                entries(self.files[INDEX].decode().replace(path + '\tauthoring', path + '\tcore'))
        unknown = 'crates/other/Cargo.toml'
        with self.assertRaisesRegex(ValueError, 'unknown file'):
            audit({**self.files, unknown: b''}, {**self.rows, unknown: ('metadata', '-')})

    def test_specialization(self):
        for owner in ('compiler', 'gameplay'):
            path = PACKAGES['legion-' + owner]
            with self.assertRaisesRegex(ValueError, 'specialization group'):
                entries(self.files[INDEX].decode().replace(path + '\t' + owner, path + '\tcore'))
            bad = self.files[path] + b'\n[build-dependencies]\nunreviewed="1"'
            with self.assertRaisesRegex(ValueError, 'package boundary: ' + path):
                audit({**self.files, path: bad}, self.rows)

    def test_package_boundaries(self):
        audit(self.files, self.rows)
        for path in PACKAGES.values():
            data = self.files[path]
            for bad in (b'[package', b'[package]\nname = 1', data.replace(b'publish = false', b'publish = 0'),
                        data.replace(DUAL.encode(), b'MIT'), data + b'\n[dev-dependencies]\nother="1"'):
                with self.subTest(path=path, bad=bad), self.assertRaisesRegex(ValueError, 'package boundary: ' + path):
                    audit({**self.files, path: bad}, self.rows)
        for path, before, after in [
            ('Cargo.toml', b'0.11.0', b'0.11.1'),
            ('Cargo.toml', b'[workspace]', b'[workspace.dependencies]\nother="1"\n[workspace]'),
            (CORE, b'[lib]', b'[dependencies]\nlegion-authoring={path="../authoring"}\n[lib]'),
            (AUTHORING, b'../composition', b'../core'),
            (AUTHORING, b'path = "../composition"', b'version = "0.11.0"'),
            (CLI, b'../authoring', b'../other/authoring'),
            (CLI, b'legion-compiler = { path = "../compiler" }', b''),
            (CLI, b'../compiler', b'../gameplay'),
            (CLI, b'path = "../compiler"', b'version = "0.11.0"'),
            (PACKAGES['legion-compiler'], b'../authoring', b'../cli'),
            ('Cargo.lock', b'"legion-compiler",', b''),
            ('Cargo.lock', b'"legion-compiler",', b'"legion-authoring",'),
            (CLI, b'[dependencies]', b'[dependencies]\nlegion-composition={path="../composition"}'),
            (CLI, b'src/main.rs', b'src/other.rs'),
            ('Cargo.lock', b'0.11.0', b'0.4.0'),
            ('Cargo.lock', b'"legion-authoring",', b'"legion-composition",'),
            ('Cargo.lock', b'"legion-composition",', b'"legion-composition", "bsgbryan-legion",'),
            ('Cargo.lock', b'[[package]]', b'[[package]]\nsource="registry+unapproved"'),
        ]:
            with self.subTest(path=path, change=after):
                self.assertIn(before, self.files[path])
                bad = self.files[path].replace(before, after, 1)
                with self.assertRaisesRegex(ValueError, 'package boundary: ' + path):
                    audit({**self.files, path: bad}, self.rows)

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
