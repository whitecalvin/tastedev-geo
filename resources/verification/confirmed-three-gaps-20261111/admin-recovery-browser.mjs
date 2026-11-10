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
const state = path.join(R, 'target/release-gate/shapefile-feature-recovery-admin-20261110');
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
      const reply=page.waitForResponse(r=>r.url().includes('/api/tastegeo/features/operations?')&&r.url().includes('prepare=true')&&r.request().method()==='GET');
      await page.getByRole('button',{name:'저장',exact:true}).click();
      const response=await reply; const body=await response.json();
      result.cases.push({id:'save',status:response.status(),body});await save();
      assert.equal(response.status(),expected);
      return body;
    }


    await stage(a,'lost-response');
    let acknowledge;
    const committed = new Promise(resolve => { acknowledge = resolve; });
    await a.route('**/api/tastegeo/features/transaction',async route=>{
      const payload=route.request().postDataJSON();
      const response=await route.fetch();
      result.lostResponse={operationKey:payload.operationKey,generation:payload.generation,status:response.status(),result:await response.json()};
      await save();acknowledge();await route.abort('failed');
    },{times:1});
    await a.getByRole('button',{name:'저장',exact:true}).click();
    await committed;assert.equal(result.lostResponse.status,200);
    await a.getByRole('button',{name:'저장 결과 확인',exact:true}).waitFor();
    await a.reload();
    const editButton=a.getByRole('button',{name:'피처 편집',exact:true});
    const inspect=a.getByRole('button',{name:'저장 결과 확인',exact:true});
    await Promise.race([editButton.waitFor(),inspect.waitFor()]);
    if(await editButton.isVisible()) await editButton.click();
    await inspect.click();
    await a.getByText(/저장했습니다 — 추가 0, 수정 1, 삭제 0/).waitFor();
    await a.getByText('저장 대기 0건',{exact:true}).waitFor();
    const unchanged=await b.evaluate(async()=>{
      const response=await fetch('/api/tastegeo/features?'+new URLSearchParams({layer:'qa:a',count:'10'}),{cache:'no-store'});
      return {status:response.status,text:await response.text()};
    });
    assert.equal(unchanged.status,200);assert.ok(unchanged.text.includes('lost-response'));
    result.cases.push({id:'committed-response-loss-reload-same-key-result',complete:true,operationKey:result.lostResponse.operationKey});await save();
    await a.screenshot({path:path.join(configuration.out,'feature-recovery-light.png')});
    await b.screenshot({path:path.join(configuration.out,'feature-recovery-dark.png')});
    result.scope='Actual production Admin lost successful save response, reload, original-key lookup and cleared draft; independent Edge reads saved value.';
    result.complete=true;
    const map=a.getByLabel('qa:a 지도',{exact:true});const box=await map.boundingBox();assert.ok(box);await map.click({position:{x:box.width/2,y:box.height/2}});
    await a.getByLabel(/^label/).waitFor();await stage(a,'blocked-maintenance');
    const recovery=await a.evaluate(async()=>{
      const url='/api/tastegeo/features/recovery?layer=qa%3Aa';
      const read=await fetch(url,{cache:'no-store'});const state=await read.json();
      if(read.status!==200)return {read:read.status,body:state};
      const response=await fetch(url,{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({layer:'qa:a',action:'begin',revision:state.revision,binding:state.binding})});
      return {read:read.status,status:response.status,body:await response.json()};
    });
    assert.equal(recovery.status,200);assert.equal(recovery.body.phase,'maintenance');
    const blocked=await saveFeature(a,503);assert.equal(blocked.code,'EDIT_RECOVERY_UNAVAILABLE');assert.ok(blocked.message.includes('초안은 보존'));assert.ok(blocked.message.includes('운영자 복구 점검'));
    await a.getByText('저장 대기 1건',{exact:true}).waitFor();
    await a.reload();
    const stored=await a.evaluate(()=>Object.values(localStorage).concat(Object.values(sessionStorage)).join(''));
    assert.ok(stored.includes('blocked-maintenance'),'Blocked draft must survive a reload');
    result.cases.push({id:'per-database-maintenance-keeps-browser-draft',status:503,phase:recovery.body.phase,message:blocked.message});await save();
    for(const [index,browser] of [chrome,edge].entries()) {
      const context=index===0?a.context():b.context();const page=await context.newPage();pages.push(page);
      await page.goto(base+'/admin/catalog/new-store?kind=raster&workspace=qa&__connection=default&__connectionVersion='+new URL(a.url()).searchParams.get('__connectionVersion'));
      await page.getByRole('button',{name:'다음',exact:true}).click();
      const url=page.getByLabel('COG URL',{exact:true});await url.waitFor();
      await url.fill('https://example.com/source.tif?signature=fixture-signature');
      assert.equal(await page.evaluate(()=>Object.values(sessionStorage).join('').includes('fixture-signature')),false);
      await page.getByLabel('환경 변수 이름',{exact:true}).click();
      await page.getByLabel('환경 변수 이름',{exact:true}).fill('COG_AUTH');
      await url.fill('https://example.com/source.tif');
      await page.reload();await page.getByLabel('COG URL',{exact:true}).waitFor();
      assert.equal(await page.getByLabel('COG URL',{exact:true}).inputValue(),'https://example.com/source.tif');
      assert.equal(await page.getByLabel('환경 변수 이름',{exact:true}).inputValue(),'COG_AUTH');
      await page.screenshot({path:path.join(configuration.out,index===0?'cog-source-light.png':'cog-source-dark.png')});
      result.cases.push({id:'cog-public-target-and-reference-draft',browser:index===0?'chrome':'msedge',secretQueryPersisted:false});await save();
    }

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
  assert.equal(state, path.join(R, 'target/release-gate/shapefile-feature-recovery-admin-20261110'));
  assert.equal((await lstat(state)).isSymbolicLink(), false);
  assert.equal(await realpath(state), path.join(await realpath(path.dirname(state)), 'shapefile-feature-recovery-admin-20261110'));
  await rm(state, { recursive: true });
}
