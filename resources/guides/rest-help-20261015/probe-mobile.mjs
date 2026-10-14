import { createRequire } from 'node:module';
import { writeFileSync } from 'node:fs';
import { resolve, join } from 'node:path';
const repo = resolve(import.meta.dirname, '../../..'), root = join(repo, 'resources/verification/rest-help-20261015');
const { chromium } = createRequire(join(repo, 'apps/admin/package.json'))('@playwright/test');
const browser = await chromium.launch({ headless: true }), base = 'http://localhost:3263';
try {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, locale: 'ko-KR' }), page = await context.newPage();
  await page.goto(base + '/login'); await page.locator('[name=username]').fill('rest-viewer'); await page.locator('[name=password]').fill('isolated-rest-password-only-0123456789');
  await page.locator('button[type=submit]').click(); await page.waitForURL('**/admin/**');
  const list = await (await context.request.get(base + '/api/servers')).json(); await context.request.post(base + '/api/servers/select', { headers: { Origin: base }, data: { id: list.servers[0].id } });
  await page.goto(base + '/admin/help/rest-api'); await page.getByRole('heading', { name: 'REST API 문서', exact: true }).waitFor();
  await page.getByLabel('경로·메서드 검색', { exact: true }).fill('/rest/services/wms');
  const metrics = await page.evaluate(() => ({ width: innerWidth, scrollWidth: document.documentElement.scrollWidth, elements: [...document.querySelectorAll('body *')].map(element => { const box = element.getBoundingClientRect(); const style = getComputedStyle(element); return { tag: element.tagName, className: String(element.className), left: box.left, right: box.right, width: box.width, scrollWidth: element.scrollWidth, clientWidth: element.clientWidth, minWidth: style.minWidth, overflow: style.overflowX }; }).filter(one => one.width > 0 && (one.right > innerWidth + 1 || one.left < -1)).slice(0, 30) }));
  writeFileSync(join(root, 'mobile-metrics.json'), JSON.stringify(metrics, null, 2));
  await page.screenshot({ path: join(root, 'mobile-probe.png'), fullPage: true });
  console.log(JSON.stringify(metrics));
  const diagnosis = await page.evaluate(() => {
    for (const pre of document.querySelectorAll('pre.mt-1')) if (pre.parentElement) pre.parentElement.style.minWidth = '0';
    const afterGrid = document.documentElement.scrollWidth;
    const header = [...document.querySelectorAll('header')].find(one => one.classList.contains('lg:hidden'));
    const title = header?.querySelector('p');
    if (title) {
      title.className = 'min-w-0 truncate text-[15px] font-semibold';
      const row = title.nextElementSibling; if (row) row.className = 'ml-auto flex items-center gap-1';
      const switcher = row?.querySelector('div.relative'); if (switcher) switcher.className = 'relative';
      const button = switcher?.querySelector('button'); if (button) button.className = button.className.replace('h-9 w-full min-w-0', 'h-9');
      const name = switcher?.querySelector('span.truncate'); if (name) name.className = 'truncate max-w-[9rem]';
    }
    return { width: innerWidth, afterGrid, withOriginalHeader: document.documentElement.scrollWidth, diagnosticDomOnly: true };
  });
  writeFileSync(join(root, 'mobile-diagnosis.json'), JSON.stringify(diagnosis, null, 2)); console.log(JSON.stringify(diagnosis));
} finally { await browser.close(); }
