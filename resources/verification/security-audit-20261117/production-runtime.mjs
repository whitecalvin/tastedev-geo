import assert from 'node:assert/strict';
import { AsyncLocalStorage } from 'node:async_hooks';
import { once } from 'node:events';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { randomBytes } from 'node:crypto';
import { createWriteStream, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawn } from 'node:child_process';

globalThis.AsyncLocalStorage = AsyncLocalStorage;
const out = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(out, '../../..');
const build = path.join(root, 'target/admin-three-gaps');
const require = createRequire(path.join(root, 'apps/admin/package.json'));
const Module = require('node:module'), originalLoad = Module._load;
Module._load = function(name, ...args) { return name === 'server-only' || /[/\\]server-only[/\\]index\.js$/.test(name) ? {} : originalLoad.call(this, name, ...args); };
for (const key of Object.keys(process.env)) if (/^(TASTEGEO|GEOSERVER|POSTGIS|PG)/.test(key)) delete process.env[key];
process.env.NODE_ENV = 'production';
process.env.NEXT_TELEMETRY_DISABLED = '1';
process.env.TASTEGEO_ADMIN_USERNAME = 'audit-fixture';
process.env.TASTEGEO_ADMIN_PASSWORD_HASH = 'pbkdf2-sha256:310000:fixture-salt:fixture-hash';
process.env.TASTEGEO_ADMIN_SESSION_SECRET = randomBytes(32).toString('hex');
process.env.TASTEGEO_OIDC_CLIENT_ID = 'fixture-client';
process.env.TASTEGEO_AUTH_MODE = 'none';
process.env.TASTEGEO_BASE_URL = 'http://127.0.0.1:9';
const parent = path.join(root, 'target/security-audit');
mkdirSync(parent, { recursive: true });
const temporary = mkdtempSync(path.join(parent, 'runtime-'));
process.env.TASTEGEO_ADMIN_SERVERS_FILE = path.join(temporary, 'servers.json');
process.env.TASTEGEO_ADMIN_CREDENTIALS_FILE = path.join(temporary, 'credentials');
const captures = { trusted: [], untrusted: [] };
const fixtureSecret = randomBytes(24).toString('hex');
const servers = [];
let child;
const results = [];
async function stop() {
  if (child && child.exitCode === null) {
    const exited = once(child, 'exit'); child.kill(); await exited;
  }
  child = undefined;
}
async function sink(name) {
  const server = createServer((request, response) => {
    captures[name].push({ method: request.method, credentialMatched: request.headers.authorization === `Bearer ${fixtureSecret}` });
    response.setHeader('content-type', 'application/json'); response.end('{"version":"audit"}');
  });
  servers.push(server); server.listen(0, '127.0.0.1'); await once(server, 'listening');
  return `http://127.0.0.1:${server.address().port}`;
}
try {
  const trusted = await sink('trusted'), untrusted = await sink('untrusted');
  const reservation = createServer(); reservation.listen(0, '127.0.0.1'); await once(reservation, 'listening');
  const port = reservation.address().port; await new Promise(resolve => reservation.close(resolve));
  const base = `http://127.0.0.1:${port}`;
  const session = await import('../../../apps/admin/lib/auth/session.ts');
  const { serverStore, connectionInputSchema } = await import('../../../apps/admin/lib/servers/connections.ts');
  const store = serverStore({ path: process.env.TASTEGEO_ADMIN_SERVERS_FILE, sessionSecret: process.env.TASTEGEO_ADMIN_SESSION_SECRET });
  const connection = store.add(connectionInputSchema.parse({ name: 'fixture', kind: 'tastegeo', baseUrl: trusted, authMode: 'bearer', secret: fixtureSecret }));
  async function start(issuer) {
    process.env.TASTEGEO_OIDC_ISSUER = issuer;
    const log = createWriteStream(path.join(out, `runtime-${results.length}.log`));
    child = spawn(process.execPath, ['node_modules/next/dist/bin/next', 'start', '--hostname', '127.0.0.1', '--port', String(port)], { cwd: build, env: process.env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
    child.stdout.pipe(log); child.stderr.pipe(log);
    for (let i = 0; i < 100; i++) {
      if (child.exitCode !== null) throw Error('Owned Admin exited before readiness');
      try { if ((await fetch(`${base}/api/health/live`, { signal: AbortSignal.timeout(500) })).ok) return; } catch { /* readiness only */ }
      await new Promise(resolve => setTimeout(resolve, 100));
    }
    throw Error('Owned Admin readiness timed out');
  }
  const cookie = token => `${session.ADMIN_SESSION_COOKIE}=${token}`;
  const identity = token => fetch(`${base}/api/auth/identity`, { headers: { cookie: cookie(token) } });
  await start('https://issuer-a.invalid');
  const old = session.createSsoSessionToken({ subject: 'fixture', username: 'fixture', displayName: 'Fixture', role: 'admin' });
  assert.equal((await identity(old.token)).status, 200);
  const probe = (target, secret, token = old.token) => fetch(`${base}/api/servers/test`, { method: 'POST', headers: { cookie: cookie(token), origin: base, 'content-type': 'application/json' }, body: JSON.stringify({ id: connection.id, connection: { name: 'fixture', kind: 'tastegeo', baseUrl: target, authMode: 'bearer', secret } }) });
  const blocked = await probe(untrusted, ''); assert.equal(blocked.status, 400);
  assert.equal((await blocked.json()).code, 'CONNECTION_CREDENTIAL_REENTRY_REQUIRED');
  assert.equal(captures.untrusted.length, 0);
  assert.equal((await probe(trusted, '')).status, 200);
  assert.ok(captures.trusted.length > 0 && captures.trusted.every(x => x.credentialMatched));
  assert.equal((await probe(untrusted, 'explicit-synthetic-new-secret')).status, 200);
  assert.ok(captures.untrusted.length > 0 && captures.untrusted.every(x => !x.credentialMatched));
  results.push({ id: 'CONNECTION-SECRET-REBIND', fixed: true, actualHttp: true, hiddenSecretRequestsToChangedTarget: 0, sameTargetAccepted: true, explicitNewCredentialAccepted: true });
  await stop();
  await start('https://issuer-b.invalid');
  assert.equal((await identity(old.token)).status, 401);
  const fresh = session.createSsoSessionToken({ subject: 'fixture', username: 'fixture', displayName: 'Fixture', role: 'admin' });
  assert.equal((await identity(fresh.token)).status, 200);
  const viewer = session.createSsoSessionToken({ subject: 'viewer', username: 'viewer', displayName: 'Viewer', role: 'viewer' });
  assert.equal((await probe(trusted, '', viewer.token)).status, 403);
  results.push({ id: 'SESSION-ISSUER', fixed: true, actualHttp: true, oldSessionAfterRestart: 401, newSessionAfterRestart: 200, viewerProbe: 403, liveIdpLoginTested: false });
} finally {
  await stop();
  for (const server of servers) { server.closeAllConnections(); await new Promise(resolve => server.close(resolve)); }
  assert.ok(path.resolve(temporary).startsWith(path.resolve(parent) + path.sep));
  rmSync(temporary, { recursive: true, force: true });
  writeFileSync(path.join(out, 'production-runtime-results.json'), JSON.stringify({ results, ownedProcessesStopped: true, ownedFixtureRemoved: true }, null, 2));
}
console.log(JSON.stringify(results));
