import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createServer } from 'node:http';
import { once } from 'node:events';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { connectionInputSchema, serverStore } from '../lib/servers/connections';
import { tasteGeoRequest, normalizeClientError } from '../lib/tastegeo/client';

const originalKey = 'credential-fixture-original-session-key-32';
const changedKey = 'credential-fixture-replaced-session-key-32';

test('wrong-key and corrupt stored credentials cannot silently become anonymous upstream requests', async () => {
  let requests = 0;
  const upstream = createServer((_request, response) => { requests++; response.end('anonymous write accepted'); });
  upstream.listen(0, '127.0.0.1'); await once(upstream, 'listening');
  const address = upstream.address(); assert.ok(address && typeof address !== 'string');
  const directory = mkdtempSync(join(tmpdir(), 'geo-credentials-')), path = join(directory, 'servers.json');
  try {
    const store = serverStore({ path, sessionSecret: originalKey });
    const connection = store.add(connectionInputSchema.parse({ name: 'owned', kind: 'tastegeo', baseUrl: `http://127.0.0.1:${address.port}`, authMode: 'bearer', secret: 'fixture-token' }));
    const before = readFileSync(path);
    const replaced = serverStore({ path, sessionSecret: changedKey });
    await assert.rejects(async () => {
      const target = replaced.get(connection.id)!;
      await tasteGeoRequest('/rest/workspaces', { method: 'POST', body: '{}' }, undefined, target);
    }, { status: 503, code: 'CONNECTION_SECRET_UNAVAILABLE' });
    assert.equal(requests, 0);
    assert.deepEqual(readFileSync(path), before);
    assert.equal(store.get(connection.id)?.secret, 'fixture-token');
    const document = JSON.parse(before.toString()); document.servers[0].secret = 'v1.invalid.fixture.invalid';
    writeFileSync(path, JSON.stringify(document));
    const corrupt = readFileSync(path);
    for (const action of [() => store.get(connection.id), () => store.list(), () => store.copy(connection.id)]) {
      assert.throws(action, (error: unknown) => {
        const body = normalizeClientError(error);
        assert.equal(body.status, 503); assert.equal(body.code, 'CONNECTION_SECRET_UNAVAILABLE');
        assert.ok(!JSON.stringify(body).includes('fixture-token'));
        assert.ok(!JSON.stringify(body).includes(path));
        return true;
      });
    }
    assert.equal(requests, 0); assert.deepEqual(readFileSync(path), corrupt);
  } finally {
    upstream.closeAllConnections(); await new Promise<void>((resolve, reject) => upstream.close(error => error ? reject(error) : resolve()));
    rmSync(directory, { recursive: true, force: true });
  }
});

test('explicit anonymous, valid Basic and Bearer requests preserve their intended authentication', async () => {
  const asked: Array<string | undefined> = [];
  const upstream = createServer((request, response) => { asked.push(request.headers.authorization); response.end('ok'); });
  upstream.listen(0, '127.0.0.1'); await once(upstream, 'listening');
  const address = upstream.address(); assert.ok(address && typeof address !== 'string');
  const directory = mkdtempSync(join(tmpdir(), 'geo-auth-modes-')), path = join(directory, 'servers.json');
  try {
    const store = serverStore({ path, sessionSecret: originalKey });
    for (const authMode of ['none', 'basic', 'bearer'] as const) {
      const connection = store.add(connectionInputSchema.parse({ name: authMode, kind: 'tastegeo', baseUrl: `http://127.0.0.1:${address.port}`, authMode, username: 'fixture-user', secret: 'fixture-password' }));
      const response = await tasteGeoRequest('/rest/workspaces', {}, undefined, store.get(connection.id));
      assert.equal(await response.text(), 'ok');
    }
    assert.deepEqual(asked, [undefined, `Basic ${Buffer.from('fixture-user:fixture-password').toString('base64')}`, 'Bearer fixture-password']);
    const blank = store.add(connectionInputSchema.parse({ name: 'empty-basic', kind: 'tastegeo', baseUrl: `http://127.0.0.1:${address.port}`, authMode: 'basic', username: 'fixture-user', secret: '' }));
    assert.equal(await (await tasteGeoRequest('/rest/workspaces', {}, undefined, blank)).text(), 'ok');
    assert.equal(asked.at(-1), `Basic ${Buffer.from('fixture-user:').toString('base64')}`);
    const before = asked.length;
    await assert.rejects(tasteGeoRequest('/rest/workspaces', {}, undefined, { ...blank, authMode: 'bearer' }), (error: unknown) => {
      const body = normalizeClientError(error);
      assert.equal(body.status, 503); assert.equal(body.code, 'CONNECTION_SECRET_UNAVAILABLE'); return true;
    });
    assert.equal(asked.length, before);
  } finally {
    upstream.closeAllConnections(); await new Promise<void>((resolve, reject) => upstream.close(error => error ? reject(error) : resolve()));
    rmSync(directory, { recursive: true, force: true });
  }
});
