# SPDX-License-Identifier: MIT OR Apache-2.0
"""Black-box Phase 27 tests for the local Legion MCP and JSON CLI adapters."""

import asyncio
import json
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

WORKSPACE = next(p for p in Path(__file__).resolve().parents if (p / 'crates/composition').is_dir())
TARGET = WORKSPACE / 'target'
BINARY = TARGET / 'debug/legion'
VILLAGE = WORKSPACE / 'crates/composition/examples/village'
VERSION = '2025-11-25'
TIMEOUT = 5
EDIT = {
    'file': 'Game.legion',
    'section': 'variant red_crystal',
    'key': 'value.amount',
    'value': '20',
    'intent': 'More health',
}


def wire_name(operation: str) -> str:
    return 'legion_' + operation.replace('.', '_')


class Village(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory(dir=TARGET)))
        for name in ('Game.legion', 'scene.legion', 'Game.lock'):
            shutil.copyfile(VILLAGE / name, self.root / name)
        self.expected = self.snapshot()
        self.addCleanup(self.unchanged)

    def snapshot(self):
        return {p.name: (p.stat().st_ino, p.stat().st_mtime_ns, p.read_bytes())
                for p in self.root.iterdir() if p.is_file() and not p.is_symlink()}

    def unchanged(self):
        self.assertEqual({p.name for p in self.root.iterdir()}, set(self.expected))
        self.assertEqual(self.snapshot(), self.expected)

    def rows(self, payload):
        self.assertIsInstance(payload, dict)
        self.assertNotIn('code', payload)
        self.assertIn('rows', payload)
        rows = payload['rows']
        self.assertIsInstance(rows, list)
        for row in rows:
            self.assertIsInstance(row, dict)
            for value in row.values():
                self.assertIsInstance(value, str)
        return rows

    def haste(self, rows):
        self.assertTrue(any('Haste' in row.values() for row in rows), rows)


class CliTests(Village):
    def test_pipe_cannot_approve(self):
        result = subprocess.run(
            [BINARY, '--json', 'change.apply', self.root, *(f'{k}={v}' for k, v in EDIT.items())],
            input='APPLY\n', start_new_session=True, capture_output=True, encoding='utf-8',
            timeout=TIMEOUT, check=False,
        )
        self.assertEqual(result.returncode, 1)
        self.assertEqual(json.loads(result.stdout)['code'], 'authority.denied')

    def test_json_search(self):
        result = subprocess.run(
            [BINARY, '--json', 'catalog.search', self.root, 'term=Haste'],
            stdin=subprocess.DEVNULL, capture_output=True, encoding='utf-8', timeout=TIMEOUT, check=False,
        )
        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        self.assertEqual(result.stderr, '')
        self.haste(self.rows(json.loads(result.stdout)))


class McpTests(Village, unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        async with asyncio.timeout(TIMEOUT):
            self.server = await asyncio.create_subprocess_exec(
                BINARY, 'mcp', self.root, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                stderr=subprocess.PIPE, limit=256 * 1024 + 2,
            )
        self.addAsyncCleanup(self.shutdown)
        self.next_id = 0
        await self.request('tools/list', fault=-32002)
        hello = await self.request('initialize', {
            'protocolVersion': VERSION,
            'capabilities': {},
            'clientInfo': {'name': 'legion-tests', 'version': '1'},
        })
        self.assertEqual(hello['protocolVersion'], VERSION)
        self.assertIn('tools', hello['capabilities'])
        self.assertEqual(hello['serverInfo']['name'], 'legion')
        await self.request('tools/list', fault=-32002)
        await self.send(json.dumps({'jsonrpc': '2.0', 'method': 'notifications/initialized'}))
        self.tools = (await self.request('tools/list'))['tools']

    async def shutdown(self):
        try:
            async with asyncio.timeout(TIMEOUT):
                out, err = await self.server.communicate()
        finally:
            if self.server.returncode is None:
                self.server.kill()
                await asyncio.wait_for(self.server.wait(), TIMEOUT)
        self.assertEqual(self.server.returncode, 0, err)
        self.assertEqual(err, b'')
        self.assertEqual(out, b'', 'unexpected extra MCP output')

    async def send(self, line):
        assert self.server.stdin is not None
        self.server.stdin.write(line.encode('utf-8') + b'\n')
        await asyncio.wait_for(self.server.stdin.drain(), TIMEOUT)

    async def exchange(self, line, request_id, fault=None):
        await self.send(line)
        assert self.server.stdout is not None
        raw = await asyncio.wait_for(self.server.stdout.readline(), TIMEOUT)
        self.assertTrue(raw.endswith(b'\n'), f'missing MCP response for {line[:160]}: {raw!r}')
        reply = json.loads(raw)
        self.assertEqual(reply['jsonrpc'], '2.0')
        self.assertEqual(reply['id'], request_id, reply)
        self.unchanged()
        if fault is not None:
            self.assertNotIn('result', reply)
            self.assertEqual(reply['error']['code'], fault, reply)
            self.assertTrue(reply['error']['message'].strip())
            return reply['error']
        self.assertNotIn('error', reply)
        return reply['result']

    async def request(self, method, params=None, *, fault=None):
        self.next_id += 1
        line = json.dumps({'jsonrpc': '2.0', 'id': self.next_id, 'method': method,
                           'params': params or {}})
        return await self.exchange(line, self.next_id, fault)

    async def call(self, operation, fields=None, *, error=False, **arguments):
        arguments = (fields or {}) | arguments
        result = await self.request('tools/call', {
            'name': wire_name(operation), 'arguments': arguments,
        })
        self.assertIs(result['isError'], error, result)
        self.assertEqual(len(result['content']), 1)
        item = result['content'][0]
        self.assertEqual(item['type'], 'text')
        payload = json.loads(item['text'])
        if not error:
            return self.rows(payload)
        self.assertNotIn('rows', payload)
        for key in ('code', 'message', 'subject'):
            self.assertIsInstance(payload[key], str)
        self.assertTrue(payload['code'].strip())
        self.assertTrue(payload['message'].strip())
        return payload

    async def propose(self):
        rows = await self.call('change.propose', EDIT)
        self.assertEqual(len(rows), 2)
        self.assertEqual(rows[0]['lock_changed'], 'false')
        self.assertEqual(rows[0]['affected'], '21'.zfill(32))
        self.assertEqual(rows[1]['line'], '11')
        self.assertEqual(rows[1]['added'], 'value.amount = 20 # Maximum health only; do not heal.\n')
        proposal = rows[0]['proposal']
        self.assertTrue(proposal.strip())
        return proposal

    async def test_tools_and_authority(self):
        names = [tool['name'] for tool in self.tools]
        self.assertEqual(len(names), len(set(names)))
        for op in ('project.inspect', 'catalog.search', 'change.propose', 'change.validate',
                   'change.inspect', 'change.discard'):
            self.assertIn(wire_name(op), names)
        for name in names:
            self.assertNotIn('apply', name.split('_'))
        for name in ('legion_change_apply', 'legion_unknown', 'change.apply'):
            await self.request('tools/call', {'name': name, 'arguments': {}}, fault=-32602)
        self.assertTrue(await self.call('project.inspect'))
        self.haste(await self.call('catalog.search', term='Haste'))

    async def test_bad_frames_and_recovery(self):
        await self.exchange('{', None, -32700)
        await self.exchange('[]', None, -32600)
        # Valid JSON at the byte limit; one extra space must not spill into the next frame.
        ping = json.dumps({'jsonrpc': '2.0', 'id': 'limit', 'method': 'ping'}).ljust(64 * 1024)
        self.assertEqual(await self.exchange(ping, 'limit'), {})
        await self.exchange(ping + ' ', None, -32700)
        await self.exchange(ping + ' ' * 4096, None, -32700)
        await self.request('unknown', fault=-32601)
        self.assertEqual(await self.request('ping'), {})

    async def test_review_and_discard(self):
        proposal = await self.propose()
        await self.call('change.validate', proposal=proposal)
        self.assertTrue(await self.call('change.inspect', proposal=proposal))
        await self.call('change.discard', proposal=proposal)
        await self.call('change.inspect', proposal=proposal, error=True)

    async def test_manual_edit_invalidates_proposal(self):
        proposal = await self.propose()
        scene = self.root / 'scene.legion'
        with scene.open('ab') as stream:
            stream.write(b'\n# manual edit\n')
        self.expected['scene.legion'] = self.snapshot()['scene.legion']
        diagnostic = await self.call('change.validate', proposal=proposal, error=True)
        self.assertEqual(diagnostic['code'], 'conflict.stale', diagnostic)

    async def test_invalid_amount_and_recovery(self):
        diagnostic = await self.call('change.propose', EDIT, error=True, value='101')
        self.assertEqual(diagnostic['code'], 'parameter.invalid', diagnostic)
        await self.propose()

    async def test_gate_and_rename(self):
        gate = ('[instance east_gate]\n' + f'id = "{26:032}"\npackage = "{2:032}"\n'
                'role.player = "player3"\nrole.door = "gate3"\n')
        rows = await self.call('change.propose', intent='Add a gate', file='scene.legion', append=gate)
        self.assertEqual(rows[0]['affected'], '26'.zfill(32))
        self.assertEqual((rows[0]['bytes_after'], rows[0]['work_after'], rows[0]['code_after']),
                         ('64', '13', '256'))
        self.assertEqual(rows[0]['lock_changed'], 'false')
        rename = await self.call('change.propose', intent='Rename only', file=EDIT['file'],
                                 section=EDIT['section'], alias='ruby')
        self.assertEqual(len(rename), 2)
        self.assertEqual(rename[1]['added'], '[variant ruby]\n')
        self.assertEqual(rename[1]['removed'], '[variant red_crystal]\n')
        await self.call('change.inspect', proposal=rows[0]['proposal'], error=True)

    async def test_intent_and_authority(self):
        rows = await self.call('change.propose', EDIT, question='Heal too?')
        result = await self.call('change.validate', proposal=rows[0]['proposal'], error=True)
        self.assertEqual(result['code'], 'intent.unresolved')
        for extra in ({'approved': 'true'}, {'permission': 'filesystem'}):
            reply = await self.request('tools/call', {'name': 'legion_change_propose',
                                                      'arguments': EDIT | extra})
            self.assertTrue(reply['isError'])
            self.assertIn('Unexpected argument', reply['content'][0]['text'])
        need = {'effects': 'permanent', 'roles': '{"player":"player1"}', 'values': '{"ticks":500}'}
        haste = await self.call('catalog.assess', need, name='Haste')
        self.assertEqual(haste[0]['missing'], 'permanent')
        self.assertEqual((await self.call('reuse.plan', need))[0]['solutions'], '0')

    async def test_paging_and_stale_cursor(self):
        first = await self.call('catalog.search', limit='1')
        self.assertEqual(len(first), 2)
        second = await self.call('catalog.search', limit='1', cursor=first[1]['next_cursor'])
        self.assertNotEqual(first[0]['name'], second[0]['name'])
        with (self.root / 'scene.legion').open('ab') as stream:
            stream.write(b'\n# changed\n')
        self.expected = self.snapshot()
        result = await self.call('catalog.search', limit='1', cursor=second[1]['next_cursor'], error=True)
        self.assertEqual(result['code'], 'conflict.stale')

    async def test_lock_and_manifest(self):
        lock = (await self.call('lock.propose_update'))[0]
        self.assertEqual(lock['changed'], '')
        self.assertEqual(lock['lock'], (self.root / 'Game.lock').read_text())
        data = (await self.call('manifest.build'))[0]['hex']
        self.assertEqual(bytes.fromhex(data)[:4], b'LG26')
        self.assertEqual(await self.call('manifest.verify', hex=data), [{'status': 'verified'}])
        zero = bytes.fromhex(data).index(0) * 2
        signed = data[:zero] + '+0' + data[zero + 2:]
        for bad in ('zz', '0', signed, '00' + data[2:]):
            await self.call('manifest.verify', hex=bad, error=True)
        for target in ('native', 'wasm'):
            plan = (await self.call('target.assess', target=target))[0]
            self.assertEqual(plan['target'].lower(), target)
            self.assertEqual(plan['packages'], '4')

    async def test_supersession(self):
        field = 'Game.legion\tvariant red_crystal\tvalue.amount'
        (self.root / 'Decisions.lap').write_text(f'decisions 1\na\t{field}\t10\tBalance\t3/20\tReview\t-\n')
        self.expected = self.snapshot()
        self.assertEqual((await self.call('change.history'))[0]['id'], 'a')
        self.assertEqual((await self.call('change.propose', EDIT, error=True))['code'], 'decision.conflict')
        rows = await self.call('change.propose', EDIT, decision=f'b\t{field}\t20\tBalance\t3/30\tReview\ta')
        self.assertEqual({r['file'] for r in rows[1:]}, {'Decisions.lap', 'Game.legion'})
        await self.call('change.validate', proposal=rows[0]['proposal'])

    async def test_unavailable_names_and_paths(self):
        # Put a real, unlisted module outside ROOT, still inside a disposable sandbox.
        with tempfile.TemporaryDirectory(dir=TARGET) as sibling:
            hidden = Path(sibling) / 'HiddenVillage.legion'
            hidden.write_bytes((self.root / 'Game.legion').read_bytes() + b'\n# PrivateMarker\n')
            original = hidden.read_bytes()
            for term in ('HiddenVillage', 'PrivateMarker'):
                self.assertEqual(await self.call('catalog.search', term=term), [])
            for path in (f'../{hidden.parent.name}/{hidden.name}', str(hidden), './Game.legion'):
                with self.subTest(path=path):
                    diagnostic = await self.call('change.propose', EDIT, error=True, file=path)
                    self.assertNotIn('PrivateMarker', json.dumps(diagnostic))
                    self.assertEqual(hidden.read_bytes(), original)
            self.haste(await self.call('catalog.search', term='Haste'))


if __name__ == '__main__':
    unittest.main()
