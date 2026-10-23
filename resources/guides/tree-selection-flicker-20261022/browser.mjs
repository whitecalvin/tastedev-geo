import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, writeFileSync, openSync, readdirSync, existsSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { createHash, randomBytes, pbkdf2Sync } from 'node:crypto';
import { createServer } from 'node:net';
import { chromium } from '../../../apps/admin/node_modules/playwright-core/index.mjs';

const root = import.meta.dirname, repo = resolve(root, '../../..'), app = join(repo, 'apps/admin');
const dist = join(app, '.runtime/tree-selection-flicker-20261022');
const standalone = join(dist, 'standalone');
mkdirSync(join(standalone, '.runtime/tree-selection-flicker-20261022'), { recursive: true });
cpSync(join(dist, 'static'), join(standalone, '.runtime/tree-selection-flicker-20261022/static'), { recursive: true });
cpSync(join(app, 'public'), join(standalone, 'public'), { recursive: true });
// Next emits CommonJS while this app's package is ESM; use the existing test harness convention.
cpSync(join(standalone, 'server.js'), join(standalone, 'server.cjs'));
const sha = p => createHash('sha256').update(readFileSync(p)).digest('hex');
const inventory = dir => Object.fromEntries(readdirSync(dir, { recursive: true, withFileTypes: true }).filter(x => x.isFile()).map(x => { const p = join(x.parentPath, x.name); return [p.slice(dir.length + 1), sha(p)]; }));
const source = join(repo, 'packaging/sample-data'), before = inventory(source);
const dataDir = join(root, 'sample-data');
if (!existsSync(dataDir)) cpSync(source, dataDir, { recursive: true, errorOnExist: true, force: false });
assert.deepEqual(inventory(dataDir), before);
const exe = join(repo, 'artifacts/release/windows-x86_64/tastegeo-server.exe');
assert.equal(sha(exe), 'd1c30b2a4ea2ecab7e794bdee93e4a726aa955b839de65bc3dff9a554ef95ae8');
const clean = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(TASTEGEO_|GEOSERVER_|POSTGIS)/.test(k)));
const password = 'tree-fixture-only-20261022', salt = randomBytes(16);
const hash = `pbkdf2-sha256:100000:${salt.toString('base64url')}:${pbkdf2Sync(password, salt, 100000, 32, 'sha256').toString('base64url')}`;
const base = 'http://localhost:3337';
const stateDir = join(root, 'state-' + Date.now()), nativeToken = randomBytes(32).toString('base64url');
mkdirSync(stateDir, { recursive: true });
const env = { ...clean, __NEXT_PROCESSED_ENV: 'true', NODE_ENV: 'production', HOSTNAME: '127.0.0.1', PORT: '3337', NEXT_TELEMETRY_DISABLED: '1', TASTEGEO_TRUST_PROXY: 'false',
  TASTEGEO_ADMIN_USERNAME: 'tree-admin', TASTEGEO_ADMIN_PASSWORD_HASH: hash, TASTEGEO_ADMIN_SESSION_SECRET: randomBytes(48).toString('base64url'),
  TASTEGEO_ADMIN_CREDENTIALS_FILE: join(stateDir, 'credentials'), TASTEGEO_ADMIN_USERS_FILE: join(stateDir, 'users.json'), TASTEGEO_ADMIN_SERVERS_FILE: join(stateDir, 'servers.json'), TASTEGEO_AUDIT_FILE: join(stateDir, 'audit.jsonl'),
  TASTEGEO_BASE_URL: 'http://127.0.0.1:17871', TASTEGEO_SERVER_NAME: 'Isolated tree A', TASTEGEO_AUTH_MODE: 'bearer', TASTEGEO_BEARER_TOKEN: nativeToken, TASTEGEO_ADMIN_ALERTS: 'off', TASTEGEO_ANNOUNCEMENTS: '0' };
const children = [], cases = [];
const appendCase = cases.push.bind(cases);
cases.push = (...items) => { const n = appendCase(...items); writeFileSync(join(root, 'browser-progress.json'), JSON.stringify(cases, null, 2)); return n; };
function start(binary, args, childEnv, label, cwd = repo) {
  const child = spawn(binary, args, { cwd, env: childEnv, windowsHide: true, stdio: ['ignore', openSync(join(root, label + '.log'), 'w'), openSync(join(root, label + '-error.log'), 'w')] });
  children.push(child); return child;
}
async function ready(url, child) {
  for (let n = 0; n < 600; n++) { assert.equal(child.exitCode, null, 'Owned process exited'); try { if ((await fetch(url)).ok) return; } catch {} await new Promise(r => setTimeout(r, 200)); }
  throw Error('Readiness timeout');
}
let browser;
try {
  for (const port of [17871, 3337]) await new Promise((yes, no) => {
    const check = createServer(); check.once('error', no); check.listen(port, '127.0.0.1', () => check.close(yes));
  });
  const native = start(exe, [], { ...clean, GEOSERVER_DATA_DIR: dataDir, GEOSERVER_RS_STATE_PATH: join(stateDir, 'native.json'), GEOSERVER_RS_LISTEN_ADDRESS: '127.0.0.1:17871', GEOSERVER_RS_ADMIN_BEARER_TOKEN: nativeToken, GEOSERVER_RS_BEARER_TOKEN: randomBytes(32).toString('base64url'), GEOSERVER_RS_WATCH_DATA_DIR: 'false' }, 'native');
  await ready('http://127.0.0.1:17871/health/ready', native);
  const admin = start(process.execPath, [join(standalone, 'server.cjs')], env, 'admin', standalone);
  await ready(base + '/login', admin);
  browser = await chromium.launch({ headless: true });
  const context = await browser.newContext({ viewport: { width: 1440, height: 1000 }, locale: 'ko-KR' });
  const page = await context.newPage();
  const errors = []; page.on('pageerror', e => errors.push(e.message));
  await page.goto(base + '/login'); await page.locator('[name=username]').fill('tree-admin'); await page.locator('[name=password]').fill(password); await page.locator('button[type=submit]').click();
  await page.waitForURL('**/admin/dashboard');
  const headers = { Origin: base }, api = context.request;
  const probe = await (await api.post(base + '/api/servers/test', { headers, data: { id: 'default' } })).json();
  assert.equal(probe.ok, true, JSON.stringify(probe));
  cases.push({ name: 'real-native-authenticated-probe', probe });
  const added = await api.post(base + '/api/servers', { headers, data: { name: 'Isolated tree B', kind: 'tastegeo', baseUrl: 'http://127.0.0.1:17871', authMode: 'bearer', secret: nativeToken, timeoutMs: 10000 } });
  assert.equal(added.status(), 201, await added.text()); const other = (await added.json()).server.id;
  assert.equal((await api.post(base + '/api/servers/select', { headers, data: { id: 'default' } })).status(), 200);
  await page.goto(base + '/admin/catalog/workspaces');
  const row = path => page.locator(`[data-node="default|${path}"]`);
  await row('namespaces').waitFor();
  await page.waitForFunction(() => !document.querySelector('#main > div[hidden]'));
  const getState = () => page.evaluate(() => {
    const tree = document.querySelector('[role=tree]'); const body = document.querySelector('#main > div:last-child');
    return { top: tree.getBoundingClientRect().top, hidden: body.hidden, inert: body.inert, rows: tree.querySelectorAll('[data-node]').length, text: document.querySelector('#main').innerText.slice(0, 200) };
  });
  let release = null, mode = 'normal', writes = 0;
  await page.route('**/api/servers/select', async route => {
    writes++;
    if (mode === 'hold') { await new Promise(r => { release = r; }); }
    if (mode === 'lost') { mode = 'normal'; await route.fetch(); await route.abort('failed'); return; }
    await route.continue();
  });
  const beforeState = await getState(); mode = 'hold';
  await row('namespaces').click();
  await page.waitForFunction(() => document.querySelector('#main > div:last-child')?.inert === true);
  const pending = await getState(); assert.equal(pending.top, beforeState.top); assert.equal(pending.hidden, false); assert.equal(pending.inert, true); assert.equal(pending.rows, beforeState.rows);
  await page.screenshot({ path: join(root, 'same-connection-pending.png') });
  mode = 'normal'; release();
  await page.waitForURL('**/admin/catalog/namespaces'); await page.waitForFunction(() => !document.querySelector('#main > div:last-child')?.inert);
  assert.equal((await getState()).top, beforeState.top);
  cases.push({ name: 'same-connection-pending-keeps-tree-and-visible-inert-page', before: beforeState, pending, cookieWrites: writes });
  await row('workspaces').click(); await page.waitForURL('**/admin/catalog/workspaces'); await page.waitForFunction(() => !document.querySelector('#main > div:last-child')?.inert);
  await row('namespaces').click(); await page.waitForURL('**/admin/catalog/namespaces'); await page.waitForFunction(() => !document.querySelector('#main > div:last-child')?.inert);
  await row('dashboard').click(); await page.waitForURL('**/admin/dashboard'); await page.waitForFunction(() => !document.querySelector('#main > div:last-child')?.inert);
  cases.push({ name: 'workspaces-namespaces-dashboard-navigation', cookieWrites: writes });
  await page.screenshot({ path: join(root, 'dashboard-light.png') });
  const theme = page.getByRole('button', { name: /어둡게|어두운/ }); if (await theme.count()) await theme.first().click();
  await row('namespaces').click(); await page.waitForURL('**/admin/catalog/namespaces'); await page.waitForFunction(() => !document.querySelector('#main > div:last-child')?.inert);
  await page.screenshot({ path: join(root, 'namespaces-dark.png') });
  cases.push({ name: 'theme-navigation', theme: await page.locator('html').getAttribute('data-theme') });
  mode = 'lost'; const beforeWrites = writes;
  await row('workspaces').click(); await page.locator('.tree [role=alert]').first().waitFor();
  assert.equal(new URL(page.url()).pathname, '/admin/catalog/namespaces'); assert.equal(writes - beforeWrites, 2);
  assert.equal((await api.get(base + '/api/servers')).status(), 200);
  assert.equal((await (await api.get(base + '/api/servers')).json()).activeId, 'default');
  assert.equal((await getState()).hidden, false);
  cases.push({ name: 'lost-response-restores-cookie-without-navigating', writes: writes - beforeWrites });
  // Other connection is a real saved connection; its catalogue uses the same isolated Native fixture.
  const otherRoot = page.locator(`[data-server="${other}"]`);
  mode = 'hold'; await otherRoot.click(); await page.waitForFunction(() => document.querySelector('#main > div:last-child')?.hidden);
  const cross = await getState(); assert.equal(cross.top, beforeState.top); assert.equal(cross.hidden, true);
  mode = 'normal'; release(); await page.waitForURL(`**/admin/servers/view?id=${other}`); await page.waitForFunction(() => !document.querySelector('#main > div:last-child')?.inert);
  assert.equal((await (await api.get(base + '/api/servers')).json()).activeId, other);
  cases.push({ name: 'cross-connection-remains-blocked-until-confirmed', pending: cross });
  assert.deepEqual(errors, []);
  assert.deepEqual(inventory(source), before); assert.deepEqual(inventory(dataDir), before);
  const result = { status: 'PASS', cases, pageErrors: errors, nativeBinarySha256: sha(exe), sampleFilesUnchanged: Object.keys(before).length };
  writeFileSync(join(root, 'browser-results.json'), JSON.stringify(result, null, 2)); console.log(JSON.stringify(result));
} finally {
  await browser?.close();
  for (const child of children.reverse()) { child.kill(); if (child.exitCode === null) await new Promise(r => { const t = setTimeout(r, 5000); child.once('exit', () => { clearTimeout(t); r(); }); }); }
}
