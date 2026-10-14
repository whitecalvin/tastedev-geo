import { createRequire } from 'node:module';
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { resolve, join } from 'node:path';
import assert from 'node:assert/strict';
const repo = resolve(import.meta.dirname, '../../..'), root = join(repo, 'resources/verification/rest-help-20261015');
const { chromium } = createRequire(join(repo, 'apps/admin/package.json'))('@playwright/test');
const browser = await chromium.launch({ headless: true }), base = 'http://localhost:3263';
const results = existsSync(join(root, 'browser-results.json')) ? JSON.parse(readFileSync(join(root, 'browser-results.json'))) : [];
const done = name => results.some(one => one.name === name);
function record(name, details = {}) { if (!done(name)) results.push({ name, pass: true, ...details }); writeFileSync(join(root, 'browser-results.json'), JSON.stringify(results, null, 2)); console.log(name + '=PASS'); }
async function login(role) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 1100 }, locale: 'ko-KR' }), page = await context.newPage();
  await page.goto(base + '/login'); await page.locator('[name=username]').fill('rest-' + role); await page.locator('[name=password]').fill('isolated-rest-password-only-0123456789');
  await page.locator('button[type=submit]').click(); await page.waitForURL('**/admin/**');
  const list = await (await context.request.get(base + '/api/servers')).json();
  assert.equal((await context.request.post(base + '/api/servers/select', { headers: { Origin: base }, data: { id: list.servers[0].id } })).status(), 200);
  await page.reload(); await page.getByRole('link', { name: '도움말', exact: true }).click();
  await page.getByRole('link', { name: 'REST API 문서 · 샘플 테스트', exact: true }).click();
  await page.getByRole('heading', { name: 'REST API 문서', exact: true }).waitFor();
  return { page, context, serverId: list.servers[0].id, owner: (await (await context.request.get(base + '/api/auth/identity')).json()).owner };
}
async function select(page, id) { await page.getByLabel('실행 샘플', { exact: true }).selectOption(id); }
async function execute(page) {
  const waiting = page.waitForResponse(r => r.url().includes('/api/help/rest-test'));
  await page.getByRole('button', { name: '샘플 실행', exact: true }).click();
  const response = await waiting; assert.equal(response.status(), 200); return response.json();
}
async function mutation(page, id, workspace, newName) {
  await select(page, id); await page.getByLabel('워크스페이스', { exact: true }).fill(workspace);
  if (newName) await page.getByLabel('새 워크스페이스 이름', { exact: true }).fill(newName);
  const button = page.getByRole('button', { name: '샘플 실행', exact: true }); assert(await button.isDisabled());
  await page.getByRole('checkbox').check(); return execute(page);
}
try {
  const viewer = await login('viewer'), editor = await login('editor');
  if (!done('viewer enters help through toolbar and executes actual REST list')) {
  const read = await execute(viewer.page); assert.equal(read.upstreamStatus, 200); assert(JSON.parse(read.text).workspaces);
  record('viewer enters help through toolbar and executes actual REST list', { status: read.upstreamStatus });
  }
  if (!done('viewer write is disabled and directly refused')) {
  await select(viewer.page, 'create-workspace'); assert(await viewer.page.getByRole('button', { name: '샘플 실행', exact: true }).isDisabled());
  const denied = await viewer.context.request.post(base + '/api/help/rest-test', { headers: { 'x-tastegeo-server-id': viewer.serverId, 'x-tastegeo-draft-owner': viewer.owner }, data: { sample: 'create-workspace', params: { workspace: 'forbidden_viewer' }, confirmMutation: true } });
  assert.equal(denied.status(), 403); record('viewer write is disabled and directly refused', { status: 403 });
  }
  const readUrl = base + '/api/help/rest-test?sample=workspaces';
  if (!done('stale selected connection refused')) {
  const wrongServer = await viewer.context.request.get(readUrl, { headers: { 'x-tastegeo-server-id': 'not-selected', 'x-tastegeo-draft-owner': viewer.owner } }); assert.equal(wrongServer.status(), 409);
  record('stale selected connection refused', { status: 409 });
  }
  if (!done('unknown/traversal/unconfirmed/oversized requests refused before mutation')) {
  const readHeaders = { 'x-tastegeo-server-id': viewer.serverId, 'x-tastegeo-draft-owner': viewer.owner };
  for (const query of ['sample=not-a-sample', 'sample=workspace&workspace=..%2Fforeign']) {
    assert.equal((await viewer.context.request.get(base + '/api/help/rest-test?' + query, { headers: readHeaders })).status(), 400);
  }
  const writeHeaders = { 'x-tastegeo-server-id': editor.serverId, 'x-tastegeo-draft-owner': editor.owner };
  assert.equal((await editor.context.request.post(base + '/api/help/rest-test', { headers: writeHeaders, data: { sample: 'create-workspace', params: { workspace: 'unconfirmed' }, confirmMutation: false } })).status(), 400);
  assert.equal((await editor.context.request.post(base + '/api/help/rest-test', { headers: writeHeaders, data: { sample: 'create-workspace', params: { workspace: 'oversized' }, confirmMutation: true, padding: 'x'.repeat(5000) } })).status(), 413);
  record('unknown/traversal/unconfirmed/oversized requests refused before mutation', { statuses: [400,400,400,413] });
  }
  if (!done('explicit create succeeds and duplicate is displayed as upstream 409')) {
  const created = await mutation(editor.page, 'create-workspace', 'rest_help_fixture'); assert.equal(created.upstreamStatus, 201);
  const duplicate = await execute(editor.page); assert.equal(duplicate.upstreamStatus, 409);
  record('explicit create succeeds and duplicate is displayed as upstream 409', { created: 201, duplicate: 409 });
  }
  if (!done('actual detail query and JSON response display')) {
  await select(editor.page, 'workspace'); await editor.page.getByLabel('워크스페이스', { exact: true }).fill('rest_help_fixture'); const detail = await execute(editor.page); assert.equal(detail.upstreamStatus, 200); assert.equal(JSON.parse(detail.text).workspace.name, 'rest_help_fixture');
  record('actual detail query and JSON response display');
  }
  if (!done('actual rename/delete and subsequent 404')) {
  const renamed = await mutation(editor.page, 'rename-workspace', 'rest_help_fixture', 'rest_help_renamed'); assert.equal(renamed.upstreamStatus, 200);
  const deleted = await mutation(editor.page, 'delete-workspace', 'rest_help_renamed'); assert.equal(deleted.upstreamStatus, 200);
  await select(editor.page, 'workspace'); await editor.page.getByLabel('워크스페이스', { exact: true }).fill('rest_help_renamed'); const missing = await execute(editor.page); assert.equal(missing.upstreamStatus, 404);
  record('actual rename/delete and subsequent 404', { rename: 200, delete: 200, absent: 404 });
  }
  await editor.page.getByLabel('경로·메서드 검색', { exact: true }).fill('/rest/services/wms');
  if (!done('path search filters native API table')) {
  assert(await editor.page.locator('tbody tr').count() > 0); assert(!await editor.page.locator('tbody tr').filter({ hasText: '/rest/workspaces' }).count());
  record('path search filters native API table');
  }
  if (!done('Markdown document download contains native routes and samples')) {
  const download = editor.page.waitForEvent('download'); await editor.page.getByRole('button', { name: '문서 내려받기', exact: true }).click(); const file = await download; await file.saveAs(join(root, 'tastegeo-rest-api.md')); const document = readFileSync(join(root, 'tastegeo-rest-api.md'), 'utf8'); assert(document.includes('/rest/workspaces.json') && document.includes('POST') && document.includes('/rest/security/jwt.json'));
  record('Markdown document download contains native routes and samples');
  } else assert(readFileSync(join(root, 'tastegeo-rest-api.md'), 'utf8').includes('/rest/security/jwt.json'));
  await editor.page.screenshot({ path: join(root, 'help-dark.png'), fullPage: true });
  await editor.page.getByRole('button', { name: '밝은 테마로', exact: true }).first().click(); await editor.page.getByRole('button', { name: '어두운 테마로', exact: true }).first().waitFor();
  await editor.page.getByLabel('경로·메서드 검색', { exact: true }).focus(); await editor.page.screenshot({ path: join(root, 'help-light.png'), fullPage: true });
  await editor.page.setViewportSize({ width: 390, height: 844 }); await editor.page.screenshot({ path: join(root, 'help-mobile.png'), fullPage: true });
  assert(await editor.page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth));
  record('dark/light and narrow viewport observed without page overflow');
  const outside = await browser.newContext(); assert.equal((await outside.request.get(readUrl)).status(), 401); await outside.close(); record('unauthenticated sample request refused', { status: 401 });
  const final = await editor.context.request.get(readUrl, { headers: { 'x-tastegeo-server-id': editor.serverId, 'x-tastegeo-draft-owner': editor.owner } }); const body = await final.json(); assert(!body.text.includes('rest_help_fixture') && !body.text.includes('rest_help_renamed') && !body.text.includes('forbidden_viewer') && !body.text.includes('unconfirmed') && !body.text.includes('oversized')); record('test resources absent after cleanup');
  writeFileSync(join(root, 'browser-complete.json'), JSON.stringify({ pass: true, scenarios: results.length, operationalDataUsed: false }, null, 2));
} catch (error) {
  writeFileSync(join(root, 'browser-failure.json'), JSON.stringify({ message: error.message, stack: error.stack }, null, 2));
  for (const context of browser.contexts()) for (const page of context.pages()) await page.screenshot({ path: join(root, 'browser-failure-' + browser.contexts().indexOf(context) + '.png'), fullPage: true }).catch(() => {});
  throw error;
} finally { await browser.close(); }
