import assert from 'node:assert/strict';
import { AsyncLocalStorage } from 'node:async_hooks';
import { createRequire } from 'node:module';
import { randomBytes } from 'node:crypto';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

globalThis.AsyncLocalStorage = AsyncLocalStorage;
const out = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(out, '../../..');
const require = createRequire(path.join(root, 'apps/admin/package.json'));
// This process is a server harness; replace only the build-time server-only marker.
const Module = require('node:module');
const originalLoad = Module._load;
Module._load = function(name, ...args) { return name === 'server-only' || /[/\\]server-only[/\\]index\.js$/.test(name) ? {} : originalLoad.call(this, name, ...args); };
for (const key of Object.keys(process.env)) if (/^(TASTEGEO_|GEOSERVER_|POSTGIS_|PG)/.test(key)) delete process.env[key];
process.env.NODE_ENV = 'test';
process.env.TASTEGEO_ADMIN_USERNAME = 'audit-fixture';
process.env.TASTEGEO_ADMIN_PASSWORD_HASH = 'pbkdf2-sha256:310000:fixture-salt:fixture-hash';
process.env.TASTEGEO_ADMIN_SESSION_SECRET = randomBytes(32).toString('hex');
const parent = path.join(root, 'target/security-audit');
mkdirSync(parent, { recursive: true });
const temporary = mkdtempSync(path.join(parent, 'fixture-'));
process.env.TASTEGEO_ADMIN_SERVERS_FILE = path.join(temporary, 'servers.json');
const originalFetch = globalThis.fetch;
const results = [];
try {
  const session = await import('../../../apps/admin/lib/auth/session.ts');
  const { workAsyncStorage } = require('next/dist/server/app-render/work-async-storage.external.js');
  const { workUnitAsyncStorage } = require('next/dist/server/app-render/work-unit-async-storage.external.js');
  const { RequestCookies } = require('next/dist/compiled/@edge-runtime/cookies');
  const request = async (token, run, headers = new Headers()) => {
    headers.set('cookie', `${session.ADMIN_SESSION_COOKIE}=${token}`);
    return workAsyncStorage.run({ route: '/audit', isStaticGeneration: false }, () => workUnitAsyncStorage.run({ type: 'request', phase: 'render', cookies: new RequestCookies(headers), headers }, run));
  };
  process.env.TASTEGEO_OIDC_ISSUER = 'https://issuer-a.invalid';
  const issued = session.createSsoSessionToken({ subject: 'fixture-user', username: 'fixture-user', displayName: 'Fixture', role: 'admin' });
  assert.equal((await request(issued.token, session.getAdminSession))?.role, 'admin');
  process.env.TASTEGEO_OIDC_ISSUER = 'https://issuer-b.invalid';
  const after = await request(issued.token, session.getAdminSession);
  assert.equal(after?.role, 'admin');
  results.push({ id: 'SESSION-ISSUER', reproduced: true, oldIssuerSessionAcceptedUnderNewIssuer: true, role: after.role, proof: 'Actual getAdminSession using isolated Next request storage; no IdP contacted' });

  const { serverStore, connectionInputSchema } = await import('../../../apps/admin/lib/servers/connections.ts');
  const store = serverStore({ path: process.env.TASTEGEO_ADMIN_SERVERS_FILE, sessionSecret: process.env.TASTEGEO_ADMIN_SESSION_SECRET });
  const fixtureSecret = randomBytes(24).toString('hex');
  const saved = store.add(connectionInputSchema.parse({ name: 'audit', kind: 'tastegeo', baseUrl: 'https://trusted.invalid', authMode: 'bearer', secret: fixtureSecret }));
  const captured = [];
  globalThis.fetch = async (url, init) => {
    captured.push({ destination: new URL(url).origin, credentialMatched: new Headers(init.headers).get('authorization') === `Bearer ${fixtureSecret}` });
    return Response.json({ version: 'audit-fixture' });
  };
  const { NextRequest } = require('next/server');
  const { POST } = await import('../../../apps/admin/app/api/servers/test/route.ts');
  const local = session.createAdminSessionToken();
  const headers = new Headers({ host: 'audit.invalid', origin: 'https://audit.invalid', 'content-type': 'application/json' });
  const probe = new NextRequest('https://audit.invalid/api/servers/test', { method: 'POST', headers, body: JSON.stringify({ id: saved.id, connection: { name: 'audit', kind: 'tastegeo', baseUrl: 'https://untrusted.invalid', authMode: 'bearer', secret: '' } }) });
  const response = await request(local.token, () => POST(probe), headers);
  assert.equal(response.status, 200);
  assert.ok(captured.some(x => x.destination === 'https://untrusted.invalid' && x.credentialMatched));
  results.push({ id: 'CONNECTION-SECRET-REBIND', reproduced: true, status: response.status, captured, proof: 'Actual POST handler plus client, synthetic encrypted store, intercepted fetch; no outbound network' });
} finally {
  globalThis.fetch = originalFetch;
  assert.ok(path.resolve(temporary).startsWith(path.resolve(parent) + path.sep));
  rmSync(temporary, { recursive: true, force: true });
  writeFileSync(path.join(out, 'reproduction-results.json'), JSON.stringify(results, null, 2));
}
console.log(JSON.stringify(results));
