import { createRequire } from 'node:module';
import { writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';

const repo = resolve(import.meta.dirname, '../../..');
const root = join(repo, 'resources/verification/edit-session-recovery-20261015');
const { chromium } = createRequire(join(repo, 'apps/admin/package.json'))('@playwright/test');
const base = 'http://localhost:3261', layer = 'qa:features';
const results = [], browsers = [];
const record = (name, details = {}) => {
  results.push({ name, pass: true, ...details });
  writeFileSync(join(root, 'browser-results.json'), JSON.stringify(results, null, 2));
  console.log(name + '=PASS');
};
const field = page => page.locator('label').filter({ hasText: /^name/ }).locator('input');
async function login(page, role) {
  await page.goto(base + '/login');
  await page.getByRole('link', { name: /SSO/ }).click();
  await Promise.race([page.locator('#kc-login').waitFor({ state: 'visible' }), page.waitForURL('**/admin/**')]);
  if (await page.locator('[name=username]').isVisible()) {
    await page.locator('[name=username]').fill('sso-' + role);
    await page.locator('[name=password]').fill('isolated-sso-fixture-0123456789');
    await page.locator('#kc-login').click();
  }
  await page.waitForURL('**/admin/**');
  const status = await page.evaluate(async () => {
    const list = await (await fetch('/api/servers')).json();
    return (await fetch('/api/servers/select', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ id: list.servers[0].id }) })).status;
  });
  assert.equal(status, 200);
}
async function browser(role) {
  const instance = await chromium.launch({ headless: true }); browsers.push(instance);
  const context = await instance.newContext({ viewport: { width: 1440, height: 1100 }, locale: 'ko-KR' });
  const page = await context.newPage(); await login(page, role);
  return { context, page };
}
async function features(page) {
  return page.evaluate(async layer => (await (await fetch('/api/tastegeo/features?' + new URLSearchParams({ layer, srsName: 'EPSG:3857' }))).json()).features, layer);
}
async function editor(page, select = true, capture = 'map-before-selection') {
  const loaded = page.waitForResponse(r => r.url().includes('/api/tastegeo/features?') && r.url().includes('bbox='));
  await page.goto(base + '/admin/catalog/layers/view?workspace=qa&name=features');
  await page.getByRole('button', { name: /^(피처 편집|편집 끝내기)$/ }).waitFor();
  const toggle = page.getByRole('button', { name: '피처 편집', exact: true });
  if (await toggle.isVisible()) await toggle.click();
  const response = await loaded;
  assert.equal(response.status(), 200);
  await page.getByText('지도 범위의 피처 1개', { exact: true }).waitFor();
  if (select && !await field(page).isVisible()) {
    const box = new URL(response.url()).searchParams.get('bbox').split(',').map(Number);
    const point = (await response.json()).features[0].geometry.coordinates;
    const viewport = page.locator('.ol-viewport').first(), bounds = await viewport.boundingBox();
    await page.screenshot({ path: join(root, capture + '.png') });
    await viewport.click({ position: { x: (point[0] - box[0]) / (box[2] - box[0]) * bounds.width, y: (box[3] - point[1]) / (box[3] - box[1]) * bounds.height } });
  }
  if (select) await field(page).waitFor();
}
async function save(page, label = '저장') {
  const pending = page.waitForResponse(r => r.url().endsWith('/api/tastegeo/features/transaction') && r.request().method() === 'POST');
  await page.getByRole('button', { name: label, exact: true }).click();
  return pending;
}
export { browser, editor, field, features, save, login, browsers };
if (resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
try {
  const a = await browser('editor'), issuedAt = Date.now(), b = await browser('admin');
  await editor(a.page);
  const original = (await features(a.page))[0];
  const owner = (await (await a.context.request.get(base + '/api/auth/identity')).json()).owner;
  await field(a.page).fill('draft-owned-A');
  await a.page.getByRole('button', { name: '속성 적용', exact: true }).click();
  await a.page.getByText('저장 대기 1건', { exact: true }).waitFor();
  await field(a.page).fill('raw-owned-A');
  const before = await a.page.evaluate(() => Object.fromEntries(Object.entries(sessionStorage).filter(([key]) => key.startsWith('tastegeo-admin.edit:'))));
  assert(Object.keys(before).length > 0);
  record('pending and unapplied attribute draft persisted');
  const aCookie = (await a.context.cookies(base)).filter(c => c.name === 'tastegeo_admin_session');
  const bCookie = (await b.context.cookies(base)).filter(c => c.name === 'tastegeo_admin_session');
  await a.context.addCookies(bCookie);
  const denied = await a.context.request.post(base + '/api/tastegeo/features/transaction', { headers: { 'x-tastegeo-draft-owner': owner }, data: { layer, changes: [{ kind: 'update', id: original.id, original, properties: { name: 'wrong-account-write' } }] } });
  assert.equal(denied.status(), 409); assert.equal((await denied.json()).code, 'ACCOUNT_CHANGED');
  assert(!(await features(b.page)).some(f => f.properties.name === 'wrong-account-write'));
  record('stale account write refused without DB mutation', { status: 409 });
  await editor(a.page, false);
  await a.page.getByText('저장 대기 0건', { exact: true }).waitFor();
  assert(!await a.page.getByText('draft-owned-A', { exact: true }).count());
  assert(!await field(a.page).count());
  await a.page.screenshot({ path: join(root, 'other-account-no-draft.png'), fullPage: true });
  record('other SSO account cannot render previous pending or raw draft');
  await a.context.addCookies(aCookie);
  await editor(a.page);
  await a.page.getByText('저장 대기 1건', { exact: true }).waitFor();
  assert.equal(await field(a.page).inputValue(), 'raw-owned-A');
  record('original account recovers unchanged pending and raw fields after switch');
  const commit = await b.context.request.post(base + '/api/tastegeo/features/transaction', { data: { layer, changes: [{ kind: 'update', id: original.id, original, properties: { name: 'other-user-B' } }] } });
  assert.equal(commit.status(), 200, await commit.text());
  record('independent browser commits intervening change');
  writeFileSync(join(root, 'expiry-pending.json'), JSON.stringify({ issuedAt, ttlSeconds: 300, waitingForActualExpiry: true }));
  console.log('WAITING_FOR_ACTUAL_300_SECOND_EXPIRY');
  await a.page.waitForURL('**/login**', { timeout: 330_000 });
  const elapsedSeconds = (Date.now() - issuedAt) / 1000;
  // Cookie expiration is real time; neither server clock nor token is modified.
  assert(elapsedSeconds >= 295);
  const expired = await a.context.request.get(base + '/api/auth/identity', { headers: { cookie: aCookie.map(c => c.name + '=' + c.value).join(';') } });
  assert.equal(expired.status(), 401);
  const after = await a.page.evaluate(() => Object.fromEntries(Object.entries(sessionStorage).filter(([key]) => key.startsWith('tastegeo-admin.edit:'))));
  assert.deepEqual(after, before);
  await a.page.screenshot({ path: join(root, 'expired-with-draft.png'), fullPage: true });
  record('real RP expiry redirects and retains draft bytes', { elapsedSeconds, expiredCookieStatus: 401 });
  await login(a.page, 'editor');
  await editor(a.page);
  await a.page.getByText('저장 대기 1건', { exact: true }).waitFor();
  assert.equal(await field(a.page).inputValue(), 'raw-owned-A');
  await a.page.screenshot({ path: join(root, 'same-account-restored.png'), fullPage: true });
  record('actual SSO relogin restores pending, selection and unapplied input');
  const conflict = await save(a.page);
  assert.equal(conflict.status(), 409); assert.equal((await conflict.json()).code, 'FEATURE_CONFLICT');
  await a.page.getByText('저장 대기 1건', { exact: true }).waitFor();
  assert.equal(await field(a.page).inputValue(), 'raw-owned-A');
  assert.equal((await features(a.page))[0].properties.name, 'other-user-B');
  record('restored draft preserves original and conflicts under WFS lease');
  // Applying raw restored input must also preserve the pre-expiry original.
  await a.page.getByRole('button', { name: '속성 적용', exact: true }).click();
  assert.equal((await save(a.page)).status(), 409);
  record('restored raw input still refuses intervening server change');
  await a.page.screenshot({ path: join(root, 'restored-conflict.png'), fullPage: true });
  const overwrite = await save(a.page, '덮어쓰고 저장');
  assert.equal(overwrite.status(), 200);
  await a.page.getByText('저장 대기 0건', { exact: true }).waitFor();
  assert.equal((await features(a.page))[0].properties.name, 'raw-owned-A');
  await a.page.reload();
  await a.page.getByText('저장 대기 0건', { exact: true }).waitFor();
  record('explicit conflict resolution saves once and clears recovered draft');
  writeFileSync(join(root, 'browser-complete.json'), JSON.stringify({ pass: true, independentBrowsers: 2, scenarios: results.length, serverClockChanged: false, operationalWrites: false }, null, 2));
} catch (error) {
  writeFileSync(join(root, 'browser-failure.json'), JSON.stringify({ message: error.message, stack: error.stack }, null, 2));
  for (const instance of browsers) for (const context of instance.contexts()) for (const page of context.pages()) await page.screenshot({ path: join(root, 'failure-' + browsers.indexOf(instance) + '.png'), fullPage: true }).catch(() => {});
  throw error;
} finally { for (const instance of browsers) await instance.close(); }
}
