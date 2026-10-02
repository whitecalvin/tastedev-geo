import assert from 'node:assert/strict';
import { afterEach, beforeEach, describe, it, mock } from 'node:test';
import { resetEnvironmentForTests } from '@/lib/tastegeo/env';
import { GET as getLive } from '@/app/api/health/live/route';
import { GET as getReady } from '@/app/api/health/ready/route';

describe('service health routes', () => {
  beforeEach(() => {
    process.env.TASTEGEO_BASE_URL = 'http://127.0.0.1:8081';
    process.env.TASTEGEO_AUTH_MODE = 'none';
    process.env.TASTEGEO_REQUEST_TIMEOUT_MS = '1000';
    resetEnvironmentForTests();
  });

  afterEach(() => {
    mock.restoreAll();
    resetEnvironmentForTests();
  });

  it('reports the Admin process as live without an upstream request', async () => {
    const response = getLive();
    assert.equal(response.status, 200);
    assert.deepEqual(await response.json(), {
      status: 'ok',
      component: 'tastegeo-admin',
    });
  });

  it('reports ready only after the TasteGeo server is ready', async () => {
    mock.method(globalThis, 'fetch', async () => new Response('{}', { status: 200 }));
    const response = await getReady();
    assert.equal(response.status, 200);
    assert.deepEqual(await response.json(), { status: 'ready', upstream: 'ready' });
  });

  it('fails closed without forwarding upstream error details', async () => {
    mock.method(globalThis, 'fetch', async () => { throw new Error('connection failed'); });
    const response = await getReady();
    assert.equal(response.status, 503);
    assert.deepEqual(await response.json(), {
      status: 'not_ready',
      upstream: 'unavailable',
    });
  });
});
