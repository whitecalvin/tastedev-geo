// Actual compiled Admin, independent browser contexts, owned loopback Server only.
import assert from 'node:assert/strict';
import { randomBytes, pbkdf2Sync } from 'node:crypto';
import { spawn } from 'node:child_process';
import { createRequire } from 'node:module';
import { createServer } from 'node:net';
import { mkdir, readFile, writeFile, rm, realpath, lstat } from 'node:fs/promises';
import { createWriteStream } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const E = path.dirname(fileURLToPath(import.meta.url));
const R = "D:\\works\\projects\\GXSOFT\\TASTEDEV\\sources\\v1.0\\tastedev-geo";
const A = path.join(R, 'target/admin-three-gaps');
const require = createRequire(path.join(A, 'package.json'));
const { chromium } = require('@playwright/test');
let input = '';
for await (const chunk of process.stdin) input += chunk;
const configuration = JSON.parse(input);
assert.match(configuration.native.url, /^http:\/\/127\.0\.0\.1:\d+$/);
assert.match(configuration.native.auth, /^Bearer /);
const state = path.join(R, 'target/release-gate/confirmed-three-admin-runtime-20261111');
await mkdir(state); // Never silently overwrite an unfinished owned fixture.
Object.assign(process.env, { TEMP: state, TMP: state, TMPDIR: state });
const result = { buildId: (await readFile(path.join(A, '.next/BUILD_ID'), 'utf8')).trim(), cases: [], complete: false };
const save = () => writeFile(path.join(configuration.out, 'admin-browser.json'), JSON.stringify(result, null, 2)+'\n');
const password = randomBytes(24).toString('base64url');
const hash = () => { const salt = randomBytes(16); return `pbkdf2-sha256$310000$${salt.toString('base64url')}$${pbkdf2Sync(password, salt, 310000, 32, 'sha256').toString('base64url')}`; };
await writeFile(path.join(state, 'users.json'), JSON.stringify({ users: [{ id: 'dbf-viewer', username: 'dbf-viewer', displayName: 'DBF viewer', role: 'viewer', passwordHash: hash(), disabled: false, createdAt: new Date().toISOString(), updatedAt: new Date().toISOString() }] }));
const port = await new Promise((resolve, reject) => { const server = createServer(); server.once('error', reject); server.listen(0, '127.0.0.1', () => { const value = server.address().port; server.close(() => resolve(value)); }); });
const base = `http://127.0.0.1:${port}`;
const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !/^(TASTEGEO|GEOSERVER|POSTGIS|PG|NEXT_)/.test(key)));
Object.assign(env, { NODE_ENV: 'production', __NEXT_PROCESSED_ENV: 'true', NEXT_TELEMETRY_DISABLED: '1',
  TASTEGEO_ISOLATED_BUILD: '1', TASTEGEO_DIST_DIR: '.next', TASTEGEO_BASE_URL: configuration.native.url,
  TASTEGEO_AUTH_MODE: 'bearer', TASTEGEO_BEARER_TOKEN: configuration.native.auth.slice(7),
  TASTEGEO_SERVER_NAME: 'DBF isolated Native', TASTEGEO_ADMIN_USERNAME: 'dbf-admin',
  TASTEGEO_ADMIN_PASSWORD_HASH: hash(), TASTEGEO_ADMIN_SESSION_SECRET: randomBytes(48).toString('base64url'),
  TASTEGEO_ADMIN_CREDENTIALS_FILE: path.join(state, 'credentials.json'), TASTEGEO_ADMIN_USERS_FILE: path.join(state, 'users.json'),
  TASTEGEO_ADMIN_SERVERS_FILE: path.join(state, 'servers.json'), TASTEGEO_ADMIN_AUDIT_FILE: path.join(state, 'audit.jsonl'),
  TASTEGEO_ADMIN_PUBLICATIONS_DIR: path.join(state, 'publications'), TASTEGEO_ADMIN_EDIT_OPERATIONS_DIR: path.join(state, 'edits'),
  TASTEGEO_ADMIN_RESPONSE_SPOOL_DIR: path.join(state, 'spool'), NEXT_PUBLIC_SITE_URL: base,
  TEMP: state, TMP: state, TMPDIR: state });
const log = createWriteStream(path.join(configuration.out, 'admin-runtime.log'));
await new Promise((resolve, reject) => { log.once('open', resolve); log.once('error', reject); });
const child = spawn(process.execPath, [path.join(A, 'node_modules/next/dist/bin/next'), 'start', '--hostname', '127.0.0.1', '--port', String(port)],
  { cwd: A, env, windowsHide: true, stdio: ['ignore', log, log] });
result.runtime = { baseUrl: base, pid: child.pid, state, owned: true };
await save();
const browsers = [];
const pages = [];
try {
  for (let i = 0; ; i++) {
    assert.equal(child.exitCode, null, 'Owned Admin exited before readiness');
    try { if ((await fetch(base+'/login')).status === 200) break; } catch {}
    assert.ok(i < 120, 'Admin readiness deadline');
    await new Promise(resolve => setTimeout(resolve, 500));
  }
  const chrome = await chromium.launch({ headless: true, channel: 'chrome' });
  browsers.push(chrome);
  const edge = await chromium.launch({ headless: true, channel: 'msedge' });
  browsers.push(edge);
  result.browsers = [{ channel: 'chrome', version: chrome.version() }, { channel: 'msedge', version: edge.version() }];
  const route = '/admin/catalog/layers/view?'+new URLSearchParams({ workspace: configuration.workspace, name: 'a', __connection: 'default' });
  async function selectWorkspace(page) {
    const edit = page.getByRole('button', { name: '피처 편집', exact: true });
    const confirmation = page.getByRole('button', { name: '현재 연결 확인 후 계속', exact: true });
    await Promise.race([edit.waitFor(), confirmation.waitFor()]);
    if (await confirmation.isVisible()) {
      assert.ok((await page.locator('body').innerText()).includes(configuration.native.url));
      await page.getByRole('checkbox', {name:'현재 실행 대상을 확인했습니다.',exact:true}).check();
      await confirmation.click();
    }
    await edit.click();
    await page.getByText('지도 범위의 피처 5개',{exact:true}).waitFor();
  }
  async function openEditor(page) { await selectWorkspace(page); }
  async function pageFor(username, colorScheme, browser = chrome) {
    const context = await browser.newContext({ locale: 'ko-KR', colorScheme, viewport: { width: 1440, height: 1000 } });
    const page = await context.newPage();
    pages.push(page);
    page.setDefaultTimeout(30000);
    await page.goto(base+'/login');
    await page.locator('input[name=username]').fill(username);
    await page.locator('input[name=password]').fill(password);
    await Promise.all([page.waitForURL('**/admin/**'), page.locator('button[type=submit]').click()]);
    await page.goto(base+route);
    if (username === 'dbf-admin' && !configuration.gmlNameOnly) await openEditor(page);
    else await selectWorkspace(page);
    return page;
  }

  if (configuration.featureWorkflow) {
    const a = await pageFor('dbf-admin', 'light');
    const b = await pageFor('dbf-admin', 'dark', edge);
    async function selectMiddle(page) {
      const map = page.getByLabel('qa:a 지도',{exact:true});
      const box = await map.boundingBox(); assert.ok(box);
      await map.click({position:{x:box.width/2,y:box.height/2}});
      await page.getByLabel(/^label/).waitFor();
      assert.equal(await page.getByLabel(/^label/).inputValue(), 'row-3');
    }
    await selectMiddle(a); await selectMiddle(b);
    async function stage(page,text) {
      await page.getByLabel(/^label/).fill(text);
      await page.getByRole('button',{name:'속성 적용',exact:true}).click();
      await page.getByText('저장 대기 1건',{exact:true}).waitFor();
    }
    async function saveFeature(page,expected) {
      const reply=page.waitForResponse(r=>r.url().endsWith('/api/tastegeo/features/transaction')&&r.request().method()==='POST');
      await page.getByRole('button',{name:'저장',exact:true}).click();
      const response=await reply; const body=await response.json();
      result.cases.push({id:'save',status:response.status(),body});await save();
      assert.equal(response.status(),expected);
      return body;
    }


    await stage(a,'chrome-writer'); await stage(b,'edge-stale');
    await saveFeature(a,200);
    await a.getByText(/저장했습니다 — 추가 0, 수정 1, 삭제 0/).waitFor();
    const stale=await saveFeature(b,409);assert.equal(stale.code,'FEATURE_CONFLICT');
    await b.getByText('다른 사용자가 먼저 바꾼 피처가 있습니다',{exact:true}).waitFor();
    await b.getByRole('button',{name:'그 피처의 변경 버리기',exact:true}).click();
    await b.getByText('저장 대기 0건',{exact:true}).waitFor();
    await a.getByText('내 저장 작업',{exact:true}).click();
    const operations=a.locator('details').filter({has:a.getByText('내 저장 작업',{exact:true})});
    await operations.getByRole('button',{name:'새로 고침',exact:true}).click();
    await operations.getByRole('button',{name:'결과 조회',exact:true}).first().click();
    await operations.getByText(/저장 완료/).waitFor();
    result.cases.push({id:'completed-operation-result-query',complete:true});await save();
    await a.screenshot({path:path.join(configuration.out,'feature-edit-light.png')});
    await b.screenshot({path:path.join(configuration.out,'feature-conflict-dark.png')});
    result.scope='Actual Chrome/Edge Shapefile point edit, stale conflict and own completed operation lookup; not response-loss acceptance';
    result.complete=true;
  } else if (configuration.gmlNameOnly) {
    result.scope = 'Current compiled Admin schema API in real browsers; no Shapefile write claim';
    for (const [index, browser] of [chrome, edge].entries()) {
      const page = await pageFor('dbf-admin', 'light', browser);
      for (const store of configuration.stores) {
        const observed = await page.evaluate(async ({ workspace, store }) => {
          const response = await fetch('/api/tastegeo/features/schema?' + new URLSearchParams({ layer: `${workspace}:${store}` }), { cache: 'no-store' });
          return { status: response.status, schema: await response.json() };
        }, { workspace: configuration.workspace, store });
        assert.equal(observed.status, 200);
        const names = observed.schema.fields.filter(field => field.name === 'name');
        assert.equal(names.length, 1);
        assert.equal(names[0].type, 'string');
        assert.equal(names[0].nillable, true);
        assert.equal(names[0].required, false);
        assert.equal(names[0].immutable, undefined);
        assert.equal(observed.schema.geometry.name, 'the_geom');
        result.cases.push({ id: 'inherited-name-production-schema', browser: index === 0 ? 'chrome' : 'msedge', store, ...observed });
        await save();
      }
    }
    result.complete = true;
  } else {
  const a = await pageFor('dbf-admin', 'light');
  const b = await pageFor('dbf-admin', 'dark', edge);
  const dialog = page => page.getByRole('dialog');
  const zone = page => dialog(page).getByLabel(/Shapefile (시간대|time zone)/);
  const charset = page => dialog(page).getByLabel(/Shapefile (문자셋|charset)/);
  await zone(a).waitFor();
  await zone(b).waitFor();
  const mutation = page => page.waitForResponse(response => response.url().includes('/api/tastegeo/catalog/datastores/') && response.request().method() === 'PUT');
  async function store(page, expected) {
    const pending = mutation(page);
    await dialog(page).getByRole('button', { name: /^(저장|Save)$/ }).click();
    const response = await pending;
    assert.equal(response.status(), expected);
    return response.status();
  }
  await charset(a).fill('UTF-8');
  await zone(a).fill('UTC');
  result.cases.push({ id: 'form-save', status: await store(a, 200) }); await save();
  await zone(b).fill('Asia/Seoul');
  result.cases.push({ id: 'second-browser-stale-save', status: await store(b, 412) }); await save();
  assert.equal(await zone(b).inputValue(), 'Asia/Seoul', 'Rejected draft must survive');
  await dialog(b).getByRole('button', { name: /현재 데이터 비교|Compare current data/ }).click();
  await dialog(b).getByRole('button', { name: /현재 기준으로 초안 다시 준비/ }).click();
  result.cases.push({ id: 'explicit-rebase-save', status: await store(b, 200) }); await save();
  await a.goto(base+route);
  await openEditor(a);
  await zone(a).waitFor();
  assert.equal(await zone(a).inputValue(), 'Asia/Seoul');
  assert.equal(await charset(a).inputValue(), 'UTF-8');
  await a.screenshot({ path: path.join(configuration.out, 'admin-decoding-light.png') });
  await charset(a).fill('');
  await zone(a).fill('');
  result.cases.push({ id: 'explicit-reset-save', status: await store(a, 200) }); await save();
  await a.goto(base+route);
  await openEditor(a);
  await zone(a).waitFor();
  assert.equal(await zone(a).inputValue(), '');
  assert.equal(await charset(a).inputValue(), '');
  const viewer = await pageFor('dbf-viewer', 'light');
  const viewerEdit = viewer.getByRole('button', { name: `${configuration.store} 수정`, exact: true });
  await viewerEdit.waitFor();
  assert.equal(await viewerEdit.isDisabled(), true);
  const readerStatus = await viewer.evaluate(async ({ workspace, store }) => {
    const url = `/api/tastegeo/catalog/datastores/${store}?workspace=${encodeURIComponent(workspace)}`;
    const current = await fetch(url);
    if (current.status !== 200) return { read: current.status };
    const identity = await (await fetch('/api/auth/identity')).json();
    const response = await fetch(url, {
      method: 'PUT', headers: { 'content-type': 'application/json', 'x-tastegeo-draft-owner': identity.owner,
        'x-tastegeo-catalog-draft': '1', 'x-tastegeo-catalog-version': current.headers.get('x-tastegeo-catalog-version') },
      body: JSON.stringify({ name: store, payload: { dataStore: { name: store, connectionParameters: { timezone: { string: 'UTC' } } } } }),
    });
    return { read: current.status, write: response.status };
  }, { workspace: configuration.workspace, store: configuration.store });
  assert.deepEqual(readerStatus, { read: 200, write: 403 });
  result.cases.push({ id: 'viewer-forged-write-denied', ...readerStatus });
  result.complete = true;
  }
} catch (error) {
  result.failure = { name: error.name, message: String(error.message).replaceAll(password, '[redacted]') };
  result.visiblePages = [];
  for (const [index, page] of pages.entries()) {
    result.visiblePages.push({ index, url: page.url(), text: (await page.locator('body').innerText().catch(() => '')).slice(0, 16000).replaceAll(password, '[redacted]') });
    await page.screenshot({ path: path.join(configuration.out, `admin-failure-${index}.png`), mask: [page.locator('input[type=password]')] }).catch(() => {});
  }
  process.exitCode = 1;
  console.error('Browser validation failed; see sanitized admin-browser.json');
} finally {
  for (const browser of browsers.reverse()) await browser.close();
  child.kill();
  if (child.exitCode === null) await new Promise(resolve => child.once('exit', resolve));
  log.end();
  result.ownedAdminStopped = child.exitCode !== null || child.signalCode !== null;
  try { await writeFile(path.join(configuration.out, 'admin-browser-audit.jsonl'), await readFile(path.join(state, 'audit.jsonl'))); }
  catch (error) { if (error.code !== 'ENOENT') throw error; }
  await save();
  assert.ok(result.ownedAdminStopped);
  assert.equal(state, path.join(R, 'target/release-gate/confirmed-three-admin-runtime-20261111'));
  assert.equal((await lstat(state)).isSymbolicLink(), false);
  assert.equal(await realpath(state), path.join(await realpath(path.dirname(state)), 'confirmed-three-admin-runtime-20261111'));
  await rm(state, { recursive: true });
}
