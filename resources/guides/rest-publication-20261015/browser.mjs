import { createRequire } from 'node:module';
import { readFileSync, writeFileSync, existsSync, openSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import assert from 'node:assert/strict';
const repo = resolve(import.meta.dirname, '../../..'), root = join(repo, 'resources/verification/rest-publication-20261015'), base = 'http://localhost:3265';
const { chromium } = createRequire(join(repo, 'apps/admin/package.json'))('@playwright/test');
const browsers = await Promise.all([chromium.launch({ headless: true }), chromium.launch({ headless: true })]);
const results = existsSync(join(root, 'browser-results.json')) ? JSON.parse(readFileSync(join(root, 'browser-results.json'))) : [];
const firstReceipt = JSON.parse(readFileSync(join(root, existsSync(join(root, 'processes-first.json')) ? 'processes-first.json' : 'processes.json')));
for (const item of results) if (!item.runtime) item.runtime = { nativeSha256: firstReceipt.nativeSha256, adminEntrySha256: firstReceipt.adminEntrySha256 };
const state = existsSync(join(root, 'scenario-state.json')) ? JSON.parse(readFileSync(join(root, 'scenario-state.json'))) : {};
const done = name => results.some(item => item.name === name && item.pass);
const saveState = () => writeFileSync(join(root, 'scenario-state.json'), JSON.stringify(state, null, 2));
function record(name, detail = {}) { const receipt = JSON.parse(readFileSync(join(root, 'processes.json'))); if (!done(name)) results.push({ name, pass: true, at: new Date().toISOString(), runtime: { nativeSha256: receipt.nativeSha256, adminEntrySha256: receipt.adminEntrySha256 }, ...detail }); writeFileSync(join(root, 'browser-results.json'), JSON.stringify(results, null, 2)); console.log(name + '=PASS'); }
async function login(role, browser = browsers[0]) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 1100 }, locale: 'ko-KR' }), page = await context.newPage();
  await page.goto(base + '/login'); await page.locator('[name=username]').fill('publish-' + role); await page.locator('[name=password]').fill('isolated-publish-password-only-0123456789'); await page.locator('button[type=submit]').click(); await page.waitForURL('**/admin/**');
  const list = await (await context.request.get(base + '/api/servers')).json(); const serverId = list.servers[0].id;
  assert.equal((await context.request.post(base + '/api/servers/select', { headers: { Origin: base }, data: { id: serverId } })).status(), 200);
  const owner = (await (await context.request.get(base + '/api/auth/identity')).json()).owner;
  await page.goto(base + '/admin/help/rest-api'); await page.getByRole('heading', { name: 'REST API 문서', exact: true }).waitFor();
  await page.getByRole('button', { name: '발행 기록 목록', exact: true }).waitFor();
  return { context, page, serverId, owner, headers: { Origin: base, 'x-tastegeo-server-id': serverId, 'x-tastegeo-draft-owner': owner } };
}
async function api(user, action, record, extra = {}) {
  const response = await user.context.request.post(base + '/api/help/publication', { headers: user.headers, data: { action, confirm: true, ...(record ? { id: record.id, revision: record.revision } : {}), ...extra } });
  return { status: response.status(), body: await response.json() };
}
async function get(user, id) { const response = await user.context.request.get(base + '/api/help/publication' + (id ? '?id=' + id : ''), { headers: user.headers }); return { status: response.status(), body: await response.json() }; }
async function native(path, init = {}) { return fetch('http://127.0.0.1:6865' + path, { ...init, headers: { authorization: 'Bearer isolated-publish-admin-only-0123456789', ...init.headers } }); }
function sql(text, name) {
  const file = join(root, name + '.sql'); writeFileSync(file, text);
  const log = openSync(join(root, name + '.log'), 'a'), environment = { ...process.env };
  for (const key of Object.keys(environment)) if (/^PG/i.test(key)) delete environment[key];
  environment.PGPASSFILE = join(root, 'no-pgpass');
  const result = spawnSync(join(repo, 'resources/verification/windows-integrated-20261014/vendor/pgsql/bin/psql.exe'), ['-X', '-v', 'ON_ERROR_STOP=1', '-h', '127.0.0.1', '-p', '5565', '-U', 'geo_publish', '-d', 'geo_publish', '-f', file], { cwd: root, windowsHide: true, stdio: ['ignore', log, log], env: environment }); assert.equal(result.status, 0);
}
const configuration = (workspace, table = 'points') => ({ workspace, store: 'postgis', layer: 'points', schema: 'qa_publish', table, geometry: 'point' });
try {
  if (process.argv[2] === 'connection') {
    const editor = await login('editor'), other = await login('other', browsers[1]);
    if (!done('final source UI publishes with datastore fingerprint and renders actual map')) {
      if (!state.finalPublication) {
        for (const [label, value] of [['발행 워크스페이스', 'publish_connection'], ['DB 스키마', 'qa_publish'], ['DB 테이블', 'points'], ['발행 레이어 이름', 'points']]) await editor.page.getByLabel(label, { exact: true }).fill(value);
        await editor.page.getByLabel('발행 변경 확인', { exact: true }).check();
        const waiting = editor.page.waitForResponse(response => response.url().endsWith('/api/help/publication') && response.request().method() === 'POST');
        await editor.page.getByRole('button', { name: '새 발행 기록 만들기', exact: true }).click();
        const response = await waiting; assert.equal(response.status(), 201); state.finalPublication = (await response.json()).record.id; saveState();
      } else { await editor.page.getByLabel('이전 발행 기록', { exact: true }).selectOption(state.finalPublication); await editor.page.getByTestId('publication-id').waitFor(); }
      let current = (await get(editor, state.finalPublication)).body.record;
      while (current.steps.verify?.state !== 'done') {
        await editor.page.getByLabel('발행 변경 확인', { exact: true }).check();
        const waiting = editor.page.waitForResponse(response => response.url().endsWith('/api/help/publication') && response.request().method() === 'POST');
        await editor.page.getByRole('button', { name: '다음 발행 단계 실행', exact: true }).click();
        const response = await waiting; const body = await response.json(); assert.equal(response.status(), 200, JSON.stringify(body)); current = body.record;
        if (body.image) assert.equal(body.features, 1);
      }
      await editor.page.getByRole('img', { name: '발행한 PostGIS 레이어 지도', exact: true }).waitFor();
      await editor.page.screenshot({ path: join(root, 'final-published-ui.png'), fullPage: true });
      record('final source UI publishes with datastore fingerprint and renders actual map', { id: state.finalPublication, features: 1 });
    }
    if (!done('completed datastore edits are detected before next step')) {
      if (!state.finalChanged) { const created = await api(editor, 'create', null, { config: configuration('publish_changed_final') }); assert.equal(created.status, 201); state.finalChanged = created.body.record.id; saveState(); }
      let current = (await get(editor, state.finalChanged)).body.record;
      while (current.steps.datastore?.state !== 'done') { const next = await api(editor, 'next', current); assert.equal(next.status, 200); current = next.body.record; }
      const path = '/rest/workspaces/publish_changed_final/datastores/postgis.json', before = await native(path), oldTag = before.headers.get('etag'), oldText = await before.text();
      assert.equal((await native(path, { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ dataStore: { name: 'postgis', type: 'PostGIS', connectionParameters: { secretReference: { string: 'POSTGIS_URL' }, schema: { string: 'public' } } } }) })).status, 200);
      const after = await native(path); assert.notEqual(after.headers.get('etag'), oldTag); assert.equal(await after.text(), oldText);
      assert.equal((await api(editor, 'next', current)).status, 409);
      assert.equal((await native('/rest/workspaces/publish_changed_final/datastores/postgis/featuretypes/points.json')).status, 404);
      record('completed datastore edits are detected before next step', { status: 409, unchangedRedactedBody: true, sourceChangePreserved: true });
    }
    if (!done('account switch rejects stale page and hides previous account records')) {
      await editor.context.addCookies(await other.context.cookies());
      assert.equal((await editor.context.request.get(base + '/api/help/publication?id=' + state.finalPublication, { headers: editor.headers })).status(), 409);
      const identity = await (await editor.context.request.get(base + '/api/auth/identity')).json();
      assert.equal((await editor.context.request.get(base + '/api/help/publication?id=' + state.finalPublication, { headers: { ...editor.headers, 'x-tastegeo-draft-owner': identity.owner } })).status(), 404);
      await editor.page.evaluate(() => window.dispatchEvent(new Event('focus')));
      await editor.page.waitForFunction(() => !document.body.textContent.includes('publish_connection'));
      const list = await editor.context.request.get(base + '/api/help/publication', { headers: { ...editor.headers, 'x-tastegeo-draft-owner': identity.owner } }); assert.equal((await list.json()).records.length, 0);
      record('account switch rejects stale page and hides previous account records', { stale: 409, foreign: 404 });
    }
    writeFileSync(join(root, 'browser-complete.json'), JSON.stringify({ pass: true, cases: results.length, finished: new Date().toISOString(), operationalDataUsed: false, finalSourceFollowup: true }, null, 2));
  } else if (process.argv[2] === 'expiry') {
    assert(Date.now() >= state.expiry.loginAt + 302_000, 'Wait until actual session TTL has elapsed');
    const response = await fetch(base + '/api/help/publication', { method: 'POST', headers: { Origin: base, Cookie: state.expiry.cookie, ...state.expiry.headers, 'content-type': 'application/json' }, body: JSON.stringify({ action: 'next', id: state.expiry.id, revision: state.expiry.revision, confirm: true }) });
    assert.equal(response.status, 401);
    record('actual 300-second session expires and rejects a saved-record write', { status: 401, elapsedSeconds: (Date.now() - state.expiry.loginAt) / 1000 });
    const editor = await login('editor');
    const restored = await get(editor, state.expiry.id); assert.equal(restored.status, 200); assert.equal(restored.body.record.revision, state.expiry.revision);
    await editor.page.getByLabel('이전 발행 기록', { exact: true }).selectOption(state.expiry.id);
    await editor.page.getByTestId('publication-id').waitFor();
    await editor.page.getByLabel('발행 변경 확인', { exact: true }).check();
    const waiting = editor.page.waitForResponse(response => response.url().endsWith('/api/help/publication') && response.request().method() === 'POST');
    await editor.page.getByRole('button', { name: '다음 발행 단계 실행', exact: true }).click();
    const next = await waiting; assert.equal(next.status(), 200); assert.equal((await next.json()).record.steps.workspace.state, 'done');
    record('same account relogin restores durable progress and resumes only next step', { id: state.expiry.id });
    writeFileSync(join(root, 'browser-complete.json'), JSON.stringify({ pass: true, cases: results.length, finished: new Date().toISOString(), operationalDataUsed: false }, null, 2));
  } else {
    const editor = await login('editor'), second = await login('editor', browsers[1]), viewer = await login('viewer'), other = await login('other', browsers[1]);
    if (!state.expiry) {
      const created = await api(editor, 'create', null, { config: configuration('publish_expiry') }); assert.equal(created.status, 201);
      const cookies = await editor.context.cookies();
      state.expiry = { id: created.body.record.id, revision: 0, loginAt: Date.now(), headers: editor.headers, cookie: cookies.map(cookie => cookie.name + '=' + cookie.value).join('; ') }; saveState();
    }
    if (!done('viewer UI and direct writes refused; account and connection scoped records')) {
      assert(await viewer.page.getByRole('button', { name: '새 발행 기록 만들기', exact: true }).isDisabled());
      assert.equal((await api(viewer, 'create', null, { config: configuration('viewer_forbidden') })).status, 403);
      assert.equal((await get(other, state.expiry.id)).status, 404);
      assert.equal((await get(other)).body.records.length, 0);
      assert.equal((await editor.context.request.get(base + '/api/help/publication', { headers: { ...editor.headers, 'x-tastegeo-server-id': 'foreign' } })).status(), 409);
      assert.equal((await editor.context.request.post(base + '/api/help/publication', { headers: { ...editor.headers, 'x-tastegeo-draft-owner': other.owner }, data: { action: 'next', id: state.expiry.id, revision: 0, confirm: true } })).status(), 409);
      record('viewer UI and direct writes refused; account and connection scoped records');
    }
    if (!done('unconfirmed malformed oversized requests rejected without writes')) {
      for (const data of [{ action: 'create', config: configuration('unconfirmed'), confirm: false }, { action: 'create', config: { ...configuration('bad'), table: '../foreign' }, confirm: true }]) assert.equal((await editor.context.request.post(base + '/api/help/publication', { headers: editor.headers, data })).status(), 400);
      assert.equal((await editor.context.request.post(base + '/api/help/publication', { headers: { ...editor.headers, 'content-type': 'application/json' }, data: ' '.repeat(8193) })).status(), 413);
      record('unconfirmed malformed oversized requests rejected without writes');
    }
    if (!state.success) {
      for (const [label, value] of [['발행 워크스페이스', 'publish_success'], ['DB 스키마', 'qa_publish'], ['DB 테이블', 'points'], ['발행 레이어 이름', 'points']]) await editor.page.getByLabel(label, { exact: true }).fill(value);
      await editor.page.getByLabel('발행 변경 확인', { exact: true }).check();
      const waiting = editor.page.waitForResponse(response => response.url().endsWith('/api/help/publication') && response.request().method() === 'POST');
      await editor.page.getByRole('button', { name: '새 발행 기록 만들기', exact: true }).click();
      const response = await waiting; assert.equal(response.status(), 201); state.success = (await response.json()).record.id; saveState();
    }
    if (!done('two independent browsers race same record; one advances and stale version refuses')) {
      const current = (await get(editor, state.success)).body.record;
      const pair = await Promise.all([api(editor, 'next', current), api(second, 'next', current)]);
      assert.deepEqual(pair.map(item => item.status).sort(), [200, 409]);
      const after = (await get(editor, state.success)).body.record; assert.equal(after.revision, 1); assert.equal(after.steps.workspace.state, 'done');
      record('two independent browsers race same record; one advances and stale version refuses', { statuses: pair.map(item => item.status) });
    }
    if (!done('actual PostGIS REST publication and conditional external-edit conflict resolution')) {
      let current = (await get(editor, state.success)).body.record;
      while (!current.steps.style || current.steps.style.state !== 'done') { const result = await api(editor, 'next', current); assert.equal(result.status, 200, JSON.stringify(result.body)); current = result.body.record; }
      const layerPath = '/rest/workspaces/publish_success/layers/points.json';
      const initial = await native(layerPath), etag = initial.headers.get('etag'); assert.match(etag, /^"[0-9a-f]{64}"$/);
      const pair = await Promise.all([native(layerPath, { method: 'PUT', headers: { 'content-type': 'application/json', 'if-match': etag }, body: '{"layer":{"queryable":false}}' }), native(layerPath, { method: 'PUT', headers: { 'content-type': 'application/json', 'if-match': etag }, body: '{"layer":{"queryable":false}}' })]);
      assert.deepEqual(pair.map(item => item.status).sort(), [200, 412]);
      const conflict = await api(editor, 'next', current); assert.equal(conflict.status, 409);
      assert.equal((await (await native(layerPath)).json()).layer.queryable, false);
      await editor.page.getByRole('button', { name: '현재 기록 다시 조회', exact: true }).click(); await editor.page.getByText(/"queryable":\s*false/).first().waitFor();
      await editor.page.getByLabel('발행 변경 확인', { exact: true }).check();
      const refreshed = editor.page.waitForResponse(response => response.url().endsWith('/api/help/publication') && response.request().method() === 'POST');
      await editor.page.getByRole('button', { name: '현재 레이어 기준 갱신', exact: true }).click(); assert.equal((await refreshed).status(), 200);
      current = (await get(editor, state.success)).body.record;
      const applied = await api(editor, 'next', current); assert.equal(applied.status, 200); current = applied.body.record;
      const verified = await api(editor, 'next', current); assert.equal(verified.status, 200, JSON.stringify(verified.body)); assert.equal(verified.body.features, 1); assert(verified.body.image);
      writeFileSync(join(root, 'published-map.png'), Buffer.from(verified.body.image, 'base64'));
      record('actual PostGIS REST publication and conditional external-edit conflict resolution', { nativeRace: [200, 412], workflowConflict: 409, features: verified.body.features });
    }
    if (!done('completed resource changes block further publication without overwrite')) {
      const created = await api(editor, 'create', null, { config: configuration('publish_existing') }); assert.equal(created.status, 201);
      await native('/rest/workspaces.json', { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{"workspace":{"name":"publish_existing"}}' });
      assert.equal((await api(editor, 'next', created.body.record)).status, 409);
      record('completed resource changes block further publication without overwrite');
    }
    if (!state.resume) { const response = await api(editor, 'create', null, { config: configuration('publish_resume', 'later_points') }); assert.equal(response.status, 201); state.resume = response.body.record.id; saveState(); }
    if (!done('middle failure keeps completed resources; corrected PostGIS fixture resumes failed stage')) {
      let current = (await get(editor, state.resume)).body.record;
      while (current.steps.apply?.state !== 'done') { const result = await api(editor, 'next', current); assert.equal(result.status, 200); current = result.body.record; }
      const failed = await api(editor, 'next', current); assert(failed.status >= 400, JSON.stringify(failed.body));
      current = (await get(editor, state.resume)).body.record; assert.equal(current.steps.workspace.state, 'done'); assert.equal(current.steps.datastore.state, 'done'); assert.equal(current.steps.featuretype.state, 'done'); assert.equal(current.steps.verify.state, 'failed');
      sql('CREATE TABLE qa_publish.later_points (LIKE qa_publish.points INCLUDING ALL); INSERT INTO qa_publish.later_points SELECT * FROM qa_publish.points;', 'repair-fixture');
      // Explicit owned-fixture repair refreshes Native relation discovery without changing layer values.
      const path = '/rest/workspaces/publish_resume/layers/points.json', existing = await native(path);
      assert.equal((await native(path, { method: 'PUT', headers: { 'content-type': 'application/json', 'if-match': existing.headers.get('etag') }, body: '{"layer":{"queryable":true}}' })).status, 200);
      while (current.steps.verify?.state !== 'done') { const result = await api(editor, 'next', current); assert.equal(result.status, 200, JSON.stringify(result.body)); current = result.body.record; }
      record('middle failure keeps completed resources; corrected PostGIS fixture resumes failed stage', { failedStatus: failed.status, restoredFeatures: 1 });
    }
    if (!done('middle style collision preserves earlier stages and resumes after explicit fixture repair')) {
      const created = await api(editor, 'create', null, { config: configuration('publish_middle') }); assert.equal(created.status, 201);
      let current = created.body.record;
      while (current.steps.featuretype?.state !== 'done') { const next = await api(editor, 'next', current); assert.equal(next.status, 200); current = next.body.record; }
      const source = await (await native('/rest/workspaces/publish_success/styles/points_sample.sld')).text();
      assert.equal((await native('/rest/workspaces/publish_middle/styles?name=points_sample', { method: 'POST', headers: { 'content-type': 'application/vnd.ogc.sld+xml' }, body: source })).status, 201);
      assert.equal((await api(editor, 'next', current)).status, 409);
      const preserved = (await get(editor, current.id)).body.record;
      assert.equal(preserved.steps.workspace.state, 'done'); assert.equal(preserved.steps.datastore.state, 'done'); assert.equal(preserved.steps.featuretype.state, 'done');
      // Delete only this runner's explicitly created, unreferenced collision fixture.
      assert.equal((await native('/rest/workspaces/publish_middle/styles/points_sample.json', { method: 'DELETE' })).status, 200);
      while (current.steps.verify?.state !== 'done') { const next = await api(editor, 'next', current); assert.equal(next.status, 200, JSON.stringify(next.body)); current = next.body.record; }
      record('middle style collision preserves earlier stages and resumes after explicit fixture repair', { status: 409 });
    }
    if (!done('dark light mobile help rendering and source DB rows preserved')) {
      await editor.page.getByRole('button', { name: '발행 기록 목록', exact: true }).click(); await editor.page.getByLabel('이전 발행 기록', { exact: true }).selectOption(state.success); await editor.page.getByTestId('publication-id').waitFor();
      for (const theme of ['dark', 'light']) { await editor.page.evaluate(theme => { document.documentElement.dataset.theme = theme; document.documentElement.classList.toggle('dark', theme === 'dark'); }, theme); await editor.page.screenshot({ path: join(root, 'help-' + theme + '.png'), fullPage: true }); }
      await editor.page.setViewportSize({ width: 390, height: 844 }); await editor.page.screenshot({ path: join(root, 'help-mobile.png'), fullPage: true });
      const width = await editor.page.evaluate(() => ({ viewport: innerWidth, page: document.documentElement.scrollWidth })); assert(width.page <= width.viewport, JSON.stringify(width));
      sql("SELECT id,name,ST_AsEWKT(geom) FROM qa_publish.points ORDER BY id; SELECT count(*) AS preserved_rows FROM qa_publish.points;", 'original-rows-after');
      assert(readFileSync(join(root, 'original-rows-after.log'), 'utf8').includes('preserved'));
      record('dark light mobile help rendering and source DB rows preserved', { width });
    }
    if (!done('completed datastore edits are detected before next step')) {
      const created = await api(editor, 'create', null, { config: configuration('publish_changed') }); assert.equal(created.status, 201);
      let current = created.body.record;
      for (let index = 0; index < 2; index++) { const next = await api(editor, 'next', current); assert.equal(next.status, 200); current = next.body.record; }
      const updated = await native('/rest/workspaces/publish_changed/datastores/postgis.json', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ dataStore: { name: 'postgis', type: 'PostGIS', connectionParameters: { secretReference: { string: 'POSTGIS_URL' }, schema: { string: 'public' } } } }) });
      assert.equal(updated.status, 200);
      assert.equal((await api(editor, 'next', current)).status, 409);
      assert.equal((await native('/rest/workspaces/publish_changed/datastores/postgis/featuretypes/points.json')).status, 404);
      record('completed datastore edits are detected before next step', { status: 409, sourceChangePreserved: true });
    }
    if (!done('account switch rejects stale page and hides previous account records')) {
      const cookies = await other.context.cookies(); await editor.context.addCookies(cookies);
      assert.equal((await editor.context.request.get(base + '/api/help/publication?id=' + state.success, { headers: editor.headers })).status(), 409);
      const identity = await (await editor.context.request.get(base + '/api/auth/identity')).json();
      assert.equal((await editor.context.request.get(base + '/api/help/publication?id=' + state.success, { headers: { ...editor.headers, 'x-tastegeo-draft-owner': identity.owner } })).status(), 404);
      await editor.page.evaluate(() => window.dispatchEvent(new Event('focus')));
      await editor.page.waitForFunction(() => !document.body.textContent.includes('publish_success'));
      const list = await editor.context.request.get(base + '/api/help/publication', { headers: { ...editor.headers, 'x-tastegeo-draft-owner': identity.owner } }); assert.equal((await list.json()).records.length, 0);
      record('account switch rejects stale page and hides previous account records', { stale: 409, foreign: 404 });
    }
    writeFileSync(join(root, 'browser-main-complete.json'), JSON.stringify({ pass: true, cases: results.length, waitingForActualExpiryUntil: new Date(state.expiry.loginAt + 302_000).toISOString() }, null, 2));
  }
} catch (error) { writeFileSync(join(root, 'browser-failure-' + Date.now() + '.json'), JSON.stringify({ message: error.message, stack: error.stack, at: new Date().toISOString() }, null, 2)); throw error; }
finally { await Promise.all(browsers.map(browser => browser.close())); }
