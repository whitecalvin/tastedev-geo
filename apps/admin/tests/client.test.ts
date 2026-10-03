import assert from 'node:assert/strict';
import { afterEach, beforeEach, describe, it, mock } from 'node:test';
import { resetEnvironmentForTests } from '@/lib/tastegeo/env';
import { buildTasteGeoUrl, tasteGeoRequest } from '@/lib/tastegeo/client';
import { defaultConnection } from '@/lib/servers/connections';

describe('TasteGeo server client', () => {
  beforeEach(() => {
    process.env.TASTEGEO_BASE_URL = 'http://127.0.0.1:8080';
    process.env.TASTEGEO_AUTH_MODE = 'basic';
    process.env.TASTEGEO_USERNAME = 'operator';
    process.env.TASTEGEO_PASSWORD = 'test-only-password';
    process.env.TASTEGEO_REQUEST_TIMEOUT_MS = '1000';
    resetEnvironmentForTests();
  });
  afterEach(() => { mock.restoreAll(); resetEnvironmentForTests(); });

  it('rejects non-root-relative and cross-origin paths', () => {
    assert.throws(() => buildTasteGeoUrl('https://evil.invalid/'));
    assert.throws(() => buildTasteGeoUrl('//evil.invalid/'));
  });

  it('adds authorization only to the server-side upstream call', async () => {
    const fetchMock = mock.method(globalThis, 'fetch', async () => new Response('{}', { status: 200, headers: { 'content-type': 'application/json' } }));
    await tasteGeoRequest('/health/live', {}, undefined, defaultConnection());
    const init = fetchMock.mock.calls[0].arguments[1] as RequestInit;
    assert.match(new Headers(init.headers).get('authorization') ?? '', /^Basic /);
  });

  it('does not contact any server before a connection is chosen', async () => {
    const fetchMock = mock.method(globalThis, 'fetch', async () => new Response('{}'));
    await assert.rejects(() => tasteGeoRequest('/rest/workspaces.json'), (error: unknown) => (error as { body?: { code?: string } }).body?.code === 'NO_CONNECTION');
    assert.equal(fetchMock.mock.callCount(), 0);
  });

  it('redacts credential-bearing upstream error text', async () => {
    mock.method(globalThis, 'fetch', async () => new Response('Authorization token secret', { status: 500 }));
    await assert.rejects(() => tasteGeoRequest('/rest', {}, undefined, defaultConnection()), (error: unknown) => {
      const failure = error as { body?: { status?: number; message?: string } };
      assert.equal(failure.body?.status, 500);
      assert.equal(failure.body?.message, 'TasteGeo 서버가 HTTP 500 응답을 반환했습니다.');
      return true;
    });
  });
});
