import { createRequire } from 'node:module';
import { createHash, createHmac, randomUUID } from 'node:crypto';
import { readFileSync, writeFileSync, existsSync, openSync, unlinkSync } from 'node:fs';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { hostname } from 'node:os';
import { resolve, join } from 'node:path';
import assert from 'node:assert/strict';
const repo = resolve(import.meta.dirname, '../../..'), root = join(repo, 'resources/verification/rest-publication-recovery-20261015'), base = 'http://localhost:3266';
const { chromium } = createRequire(join(repo, 'apps/admin/package.json'))('@playwright/test');
const browsers = await Promise.all([chromium.launch({ headless: true }), chromium.launch({ headless: true })]);
const read = path => JSON.parse(readFileSync(join(root, path), 'utf8').replace(/^\uFEFF/, ''));
const state = existsSync(join(root, 'scenario-state.json')) ? read('scenario-state.json') : {};
const results = existsSync(join(root, 'browser-results.json')) ? read('browser-results.json') : [];
const sha = path => createHash('sha256').update(readFileSync(path)).digest('hex');
function record(name, details = {}) { const receipt = read('processes.json'); results.push({ name, pass: true, at: new Date().toISOString(), nativeSha256: receipt.nativeSha256, adminEntrySha256: receipt.adminEntrySha256, ...details }); writeFileSync(join(root, 'browser-results.json'), JSON.stringify(results, null, 2)); console.log(name + '=PASS'); }
const done = name => results.some(item => item.name === name && item.pass);
const saveState = () => writeFileSync(join(root, 'scenario-state.json'), JSON.stringify(state, null, 2));
async function wait(test, label, timeout = 20000) { const start = Date.now(); while (!await test()) { assert(Date.now() - start < timeout, label); await new Promise(ok => setTimeout(ok, 40)); } }
function control(mode, step = 'workspace') { const token = randomUUID(); writeFileSync(join(root, 'proxy-control.json'), JSON.stringify({ mode, step, token })); return token; }
function trace(token, phase) { const lines = existsSync(join(root, 'proxy-trace.jsonl')) ? readFileSync(join(root, 'proxy-trace.jsonl'), 'utf8').trim().split('\n').filter(Boolean).map(line => JSON.parse(line)) : []; return lines.find(item => item.token === token && item.phase === phase); }
function exec(file, args, name) { const log = openSync(join(root, name + '-' + Date.now() + '.log'), 'a'); const out = spawnSync(file, args, { cwd: repo, windowsHide: true, stdio: ['ignore', log, log] }); assert.equal(out.status, 0, name); }
async function stop(name) { exec('pwsh.exe', ['-NoProfile', '-File', join(import.meta.dirname, 'stop-app.ps1'), '-Name', name], 'stop-' + name); }
async function start(name) { exec(process.execPath, [join(import.meta.dirname, 'environment.mjs'), name + '-refresh'], 'start-' + name); await wait(async () => { try { return (await fetch(name === 'admin' ? base + '/login' : 'http://127.0.0.1:6866/health/live')).status === 200; } catch { return false; } }, name + ' starts'); }
async function login(role, browser = browsers[0]) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 1000 }, locale: 'ko-KR' }), page = await context.newPage();
  await page.goto(base + '/login'); await page.locator('[name=username]').fill('publish-' + role); await page.locator('[name=password]').fill('isolated-publish-password-only-0123456789'); await page.locator('button[type=submit]').click(); await page.waitForURL('**/admin/**');
  const list = await (await context.request.get(base + '/api/servers')).json(); const serverId = list.servers[0].id;
  assert.equal((await context.request.post(base + '/api/servers/select', { headers: { Origin: base }, data: { id: serverId } })).status(), 200);
  const owner = (await (await context.request.get(base + '/api/auth/identity')).json()).owner;
  await page.goto(base + '/admin/help/rest-api'); await page.getByRole('heading', { name: 'REST API 문서', exact: true }).waitFor();
  return { context, page, owner, serverId, headers: { Origin: base, 'x-tastegeo-server-id': serverId, 'x-tastegeo-draft-owner': owner } };
}
async function api(user, action, value) { const response = await user.context.request.post(base + '/api/help/publication', { headers: user.headers, data: { action, confirm: true, ...value }, timeout: 90000 }); return { status: response.status(), body: await response.json() }; }
async function get(user, id) { const response = await user.context.request.get(base + '/api/help/publication?id=' + id, { headers: user.headers }); return { status: response.status(), body: await response.json() }; }
async function job(user, name) { if (!state[name]) { const created = await api(user, 'create', { config: { workspace: 'recovery_' + name, store: 'postgis', layer: 'points', schema: 'qa_publish', table: 'points', geometry: 'point' } }); assert.equal(created.status, 201); state[name] = created.body.record.id; saveState(); } const response = await get(user, state[name]); assert.equal(response.status, 200); return response.body.record; }
const local = record => read('state/publications/' + record.id + '.json');
const journal = () => read('state/native.json');
const keyOf = (record, step = 'workspace') => local(record).steps[step].operationKey;
const scope = (user, record) => createHmac('sha256', 'isolated-publish-session-only-0123456789-abcdefghij').update(JSON.stringify([user.owner, local(record).target])).digest('hex');
async function next(user, record) { return api(user, 'next', { id: record.id, revision: record.revision }); }
async function native(path, init = {}, ownerScope, reader = false) { return fetch('http://127.0.0.1:6866' + path, { ...init, headers: { authorization: 'Bearer isolated-publish-' + (reader ? 'reader' : 'admin') + '-only-0123456789', ...(ownerScope ? { 'x-tastegeo-publication-owner': ownerScope } : {}), ...init.headers } }); }
const receiptExists = record => !!journal().publication_operations?.[keyOf(record)];
async function uiNext(user, record) {
  await user.page.goto(base + '/admin/help/rest-api'); await user.page.getByLabel('이전 발행 기록', { exact: true }).selectOption(record.id); await user.page.getByTestId('publication-id').waitFor();
  await user.page.getByLabel('발행 변경 확인', { exact: true }).check();
  const response = user.page.waitForResponse(reply => reply.url().endsWith('/api/help/publication') && reply.request().method() === 'POST');
  await user.page.getByRole('button', { name: '다음 발행 단계 실행', exact: true }).click();
  const reply = await response; return { status: reply.status(), body: await reply.json() };
}
try {
  control('pass'); let editor = await login('editor'), other = await login('other', browsers[1]), viewer = await login('viewer');
  if (!done('response lost after commit replays original outcome without second catalog write')) {
    let current = await job(editor, 'lost'); control('drop-after');
    const lost = await next(editor, current); assert.equal(lost.status, 503);
    current = (await get(editor, current.id)).body.record; assert(receiptExists(current)); assert.equal(current.steps.workspace.state, 'pending');
    const before = journal().revision, key = keyOf(current);
    const replay = await next(editor, current); assert.equal(replay.status, 200); assert.equal(replay.body.record.steps.workspace.state, 'done');
    assert.equal(journal().revision, before); assert.equal(keyOf(current), key);
    record('response lost after commit replays original outcome without second catalog write', { stateRevision: before, status: 503 });
  }
  if (!done('Admin crash recovers dead lease and replays committed outcome through actual UI')) {
    let current = await job(editor, 'admin_crash'); const token = control('hold-after');
    const pending = next(editor, current).catch(() => null); await wait(() => trace(token, 'after'), 'proxy committed before Admin crash');
    const lease = read('state/publications/' + current.id + '.lock'); assert.equal(lease.pid, read('processes.json').processes.find(item => item.name === 'admin').pid);
    const before = journal().revision, key = keyOf(current); await stop('admin'); control('pass'); await pending; await start('admin');
    current = (await get(editor, current.id)).body.record; assert.equal(keyOf(current), key);
    const replay = await uiNext(editor, current); assert.equal(replay.status, 200, JSON.stringify(replay.body)); assert.equal(replay.body.record.lockRecoveries, 1); assert.equal(journal().revision, before);
    await editor.page.screenshot({ path: join(root, 'admin-crash-recovered.png'), fullPage: true });
    record('Admin crash recovers dead lease and replays committed outcome through actual UI', { recoveredPid: lease.pid, duplicateWrites: 0 });
  }
  if (!done('Server crash before dispatch retries same intent once after restart')) {
    let current = await job(editor, 'server_before'); const token = control('hold-before');
    const pending = next(editor, current); await wait(() => trace(token, 'before'), 'proxy holds uncommitted request');
    const key = keyOf(current); await stop('server'); control('pass'); assert.equal((await pending).status, 503); await start('server');
    assert(!journal().publication_operations?.[key]); current = (await get(editor, current.id)).body.record;
    const retry = await next(editor, current); assert.equal(retry.status, 200); assert.equal(keyOf(current), key); assert(journal().publication_operations[key]);
    record('Server crash before dispatch retries same intent once after restart');
  }
  if (!done('Admin crash before dispatch retains intent and recovers dead lease without a prior commit')) {
    let current = await job(editor, 'admin_before'); const token = control('hold-before');
    const pending = next(editor, current).catch(() => null); await wait(() => trace(token, 'before'), 'Admin intent stored before dispatch');
    const key = keyOf(current), before = journal().revision; await stop('admin'); await pending; control('pass');
    assert(!journal().publication_operations?.[key]); await start('admin');
    current = (await get(editor, current.id)).body.record; const result = await uiNext(editor, current);
    assert.equal(result.status, 200); assert.equal(result.body.record.lockRecoveries, 1); assert.equal(keyOf(current), key); assert.equal(journal().revision, before + 1);
    record('Admin crash before dispatch retains intent and recovers dead lease without a prior commit');
  }
  if (!done('Server crash after durable commit retains receipt and never repeats creation')) {
    let current = await job(editor, 'server_after'); control('drop-after'); assert.equal((await next(editor, current)).status, 503);
    const before = journal().revision, key = keyOf(current); await stop('server'); await start('server');
    current = (await get(editor, current.id)).body.record; const replay = await next(editor, current); assert.equal(replay.status, 200);
    assert.equal(journal().revision, before); assert(journal().publication_operations[key]);
    record('Server crash after durable commit retains receipt and never repeats creation', { stateRevision: before });
  }
  if (!done('live aged kernel lock blocks save; killing holder releases lock and permits same-key retry')) {
    let current = await job(editor, 'kernel');
    const holder = spawn('pwsh.exe', ['-NoProfile', '-File', join(import.meta.dirname, 'kernel-holder.ps1'), '-Root', root], { cwd: root, windowsHide: true, stdio: ['ignore', openSync(join(root, 'kernel-holder.log'), 'a'), openSync(join(root, 'kernel-holder-error.log'), 'a')] });
    try {
      await wait(() => existsSync(join(root, 'kernel-ready.json')) && read('kernel-ready.json').pid === holder.pid, 'owned kernel lock ready');
      const before = journal().revision; const denied = await next(editor, current); assert.equal(denied.status, 503); assert.equal(journal().revision, before); assert(!receiptExists(current));
      const exited = once(holder, 'exit'); holder.kill('SIGKILL'); await exited;
      current = (await get(editor, current.id)).body.record; assert.equal((await next(editor, current)).status, 200); assert.equal(journal().revision, before + 1);
      record('live aged kernel lock blocks save; killing holder releases lock and permits same-key retry');
    } finally { if (holder.exitCode === null) holder.kill('SIGKILL'); }
  }
  if (!done('simultaneous Native retries commit once and changed body or account cannot reuse receipt')) {
    const current = await job(editor, 'scope'), key = randomUUID(), path = '/rest/publication-operations/' + key, cap = scope(editor, current);
    const payload = { step: 'workspace', config: { workspace: 'recovery_native_race', store: 'postgis', layer: 'points', schema: 'qa_publish', table: 'points', geometry: 'point' } };
    const send = value => native(path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(value) }, cap);
    const before = journal().revision, pair = await Promise.all([send(payload), send(payload)]); assert(pair.every(item => item.status === 201));
    const replies = await Promise.all(pair.map(item => item.json())); assert.deepEqual(replies.map(item => item.replayed).sort(), [false, true]); assert.equal(journal().revision, before + 1);
    assert.equal((await send({ ...payload, config: { ...payload.config, workspace: 'forbidden_reuse' } })).status, 409);
    assert.equal((await native(path, {}, scope(other, current))).status, 404); assert.equal((await native(path, {}, cap)).status, 200);
    assert.equal((await native(path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(payload) }, cap, true)).status, 403);
    assert.equal((await get(other, current.id)).status, 404); assert.equal((await next(viewer, current)).status, 403);
    assert(!JSON.stringify((await get(editor, current.id)).body).includes(cap));
    record('simultaneous Native retries commit once and changed body or account cannot reuse receipt', { statuses: [201, 201, 409, 404, 403] });
  }
  if (!done('live and foreign Admin leases are never stolen and foreign users cannot recover leases')) {
    const current = await job(editor, 'guard'), path = join(root, 'state/publications', current.id + '.lock'); assert(!existsSync(path));
    for (const host of ['foreign-host', hostname()]) {
      const marker = JSON.stringify({ host, pid: process.pid, nonce: randomUUID(), at: '2000-01-01T00:00:00Z' }); writeFileSync(path, marker);
      assert.equal((await next(other, current)).status, 404); assert.equal(readFileSync(path, 'utf8'), marker);
      assert.equal((await next(editor, current)).status, 409); assert.equal(readFileSync(path, 'utf8'), marker); unlinkSync(path);
    }
    assert.equal((await native('/rest/workspaces/recovery_guard.json')).status, 404);
    record('live and foreign Admin leases are never stolen and foreign users cannot recover leases');
  }
  if (!done('replayed result refuses a datastore changed after commit instead of adopting its new schema')) {
    let current = await job(editor, 'changed'); current = (await next(editor, current)).body.record;
    control('drop-after', 'datastore'); assert.equal((await next(editor, current)).status, 503);
    const key = keyOf(current, 'datastore'), old = journal().publication_operations[key]; assert(old);
    const path = '/rest/workspaces/recovery_changed/datastores/postgis.json';
    assert.equal((await native(path, { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ dataStore: { name: 'postgis', type: 'PostGIS', connectionParameters: { secretReference: { string: 'POSTGIS_URL' }, schema: { string: 'public' } } } }) })).status, 200);
    current = (await get(editor, current.id)).body.record; assert.equal((await next(editor, current)).status, 409);
    assert.deepEqual(journal().publication_operations[key], old); assert.equal((await native('/rest/workspaces/recovery_changed/datastores/postgis/featuretypes/points.json')).status, 404);
    record('replayed result refuses a datastore changed after commit instead of adopting its new schema');
  }
  if (!done('final actual PostGIS UI publication renders map with receipts for all five writes')) {
    let current = await job(editor, 'map');
    while (current.steps.verify?.state !== 'done') { const step = await uiNext(editor, current); assert.equal(step.status, 200, JSON.stringify(step.body)); current = step.body.record; }
    for (const step of ['workspace', 'datastore', 'featuretype', 'style', 'apply']) assert(journal().publication_operations[keyOf(current, step)]);
    await editor.page.getByRole('img', { name: '발행한 PostGIS 레이어 지도', exact: true }).waitFor();
    for (const theme of ['dark', 'light']) { await editor.page.evaluate(theme => { document.documentElement.dataset.theme = theme; }, theme); await editor.page.screenshot({ path: join(root, 'map-' + theme + '.png'), fullPage: true }); }
    await editor.page.setViewportSize({ width: 390, height: 844 }); const width = await editor.page.evaluate(() => ({ viewport: innerWidth, page: document.documentElement.scrollWidth })); assert(width.page <= width.viewport); await editor.page.screenshot({ path: join(root, 'map-mobile.png'), fullPage: true });
    record('final actual PostGIS UI publication renders map with receipts for all five writes', { width, nativeReceipts: 5 });
  }
  for (const foreign of [false, true]) {
    const name = foreign ? 'lost style update preserves foreign change and refuses adoption' : 'lost conditional style update replays before checking its old ETag';
    if (done(name)) continue;
    let current = await job(editor, foreign ? 'apply_foreign' : 'apply_lost');
    while (current.steps.style?.state !== 'done') { const result = await next(editor, current); assert.equal(result.status, 200); current = result.body.record; }
    control('drop-after', 'apply'); assert.equal((await next(editor, current)).status, 503);
    const key = keyOf(current, 'apply'), old = journal().publication_operations[key]; assert(old);
    const path = '/rest/workspaces/' + current.config.workspace + '/layers/points.json';
    if (foreign) { const response = await native(path); assert.equal((await native(path, { method: 'PUT', headers: { 'content-type': 'application/json', 'if-match': response.headers.get('etag') }, body: '{"layer":{"queryable":false}}' })).status, 200); }
    const before = journal().revision; current = (await get(editor, current.id)).body.record;
    const replay = await next(editor, current); assert.equal(replay.status, foreign ? 409 : 200); assert.equal(journal().revision, before); assert.deepEqual(journal().publication_operations[key], old);
    if (foreign) assert.equal((await (await native(path)).json()).layer.queryable, false); else assert.equal(replay.body.record.steps.apply.state, 'done');
    record(name, { status: replay.status, duplicateWrites: 0 });
  }
  if (!done('two independent editor browsers retry same Admin revision; exactly one advances')) {
    const second = await login('editor', browsers[1]), current = await job(editor, 'admin_race'), before = journal().revision;
    const pair = await Promise.all([next(editor, current), next(second, current)]);
    assert.deepEqual(pair.map(value => value.status).sort(), [200, 409]); assert.equal(journal().revision, before + 1);
    assert(receiptExists(current)); record('two independent editor browsers retry same Admin revision; exactly one advances', { statuses: pair.map(value => value.status) });
  }
  writeFileSync(join(root, 'browser-complete.json'), JSON.stringify({ pass: true, cases: results.length, finished: new Date().toISOString(), operationalDataUsed: false }, null, 2));
} catch (error) { writeFileSync(join(root, 'browser-failure-' + Date.now() + '.json'), JSON.stringify({ message: error.message, stack: error.stack }, null, 2)); throw error; }
finally { await Promise.all(browsers.map(browser => browser.close())); }
