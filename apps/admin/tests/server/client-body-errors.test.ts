import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { once } from 'node:events';
import { test } from 'node:test';
import { tasteGeoRequest, TasteGeoClientError } from '@/lib/tastegeo/client';
import { defaultConnection } from '@/lib/servers/connections';

test('upstream error diagnostics retain their HTTP status while taking only a bounded prefix', async () => {
  const server = createServer((_request, response) => {
    response.writeHead(403, { 'content-type': 'text/plain' });
    response.write('x'.repeat(8192));
    // Do not finish: the client must cancel rather than wait for EOF.
  });
  server.listen(0, '127.0.0.1'); await once(server, 'listening');
  const address = server.address(); assert.ok(address && typeof address === 'object');
  try {
    await assert.rejects(tasteGeoRequest('/rest/test', {}, undefined, { ...defaultConnection(), baseUrl: `http://127.0.0.1:${address.port}`, authMode: 'none', timeoutMs: 1000 }), (error: unknown) => {
      assert.ok(error instanceof TasteGeoClientError);
      assert.equal(error.body.status, 403); assert.equal(error.body.code, 'FORBIDDEN');
      assert.equal(Buffer.byteLength(error.body.message), 4096); return true;
    });
  } finally { server.closeAllConnections(); await new Promise<void>(resolve => server.close(() => resolve())); }
});

test('a stalled upstream error body is a gateway timeout, distinct from an inbound request timeout', async () => {
  let headersSent = false;
  const server = createServer((_request, response) => { response.writeHead(500); response.flushHeaders(); headersSent = true; });
  server.listen(0, '127.0.0.1'); await once(server, 'listening');
  const address = server.address(); assert.ok(address && typeof address === 'object');
  try {
    await assert.rejects(tasteGeoRequest('/rest/test', {}, undefined, { ...defaultConnection(), baseUrl: `http://127.0.0.1:${address.port}`, authMode: 'none', timeoutMs: 200 }), (error: unknown) => error instanceof TasteGeoClientError && error.body.status === 504 && error.body.code === 'UPSTREAM_TIMEOUT');
    assert.equal(headersSent, true);
  } finally { server.closeAllConnections(); await new Promise<void>(resolve => server.close(() => resolve())); }
});
