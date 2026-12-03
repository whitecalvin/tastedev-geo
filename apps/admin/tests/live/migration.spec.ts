import { writeFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { imageSize, compareMapHref, type CompareSide } from '../../lib/tastegeo/compare';
import { chooseConnection, login, open } from '../e2e/fixtures';

// 전환 마법사를 실제 GeoServer → TASTEGEO 로 끝까지 돌리고, 단계마다 화면에 나온 결과와 그린 지도의 차이를 LIVE_REPORT 에 남긴다.

const rows = (page: Page, name: string) => page.getByRole('region', { name }).last().locator('tbody tr').evaluateAll((all) => all.map((row) => [...row.children].map((cell) => (cell as HTMLElement).innerText.replace(/\s+/g, ' ').trim())));

test('실제 GeoServer 를 TASTEGEO 로 옮긴다', async ({ page }) => {
  const report: Record<string, unknown> = {};
  const save = () => { if (process.env.LIVE_REPORT) writeFileSync(process.env.LIVE_REPORT, JSON.stringify(report, null, 1)); };
  await login(page);
  await chooseConnection(page);
  const created = await page.request.post('/api/servers', {
    headers: { origin: new URL(page.url()).origin },
    data: { name: '전환 대상 TASTEGEO', kind: 'tastegeo', baseUrl: process.env.LIVE_TASTEGEO, authMode: 'bearer', secret: process.env.LIVE_TASTEGEO_TOKEN },
  });
  expect(created.status(), await created.text()).toBe(201);
  await open(page, '/admin/servers/migration');
  await page.getByRole('combobox', { name: '원본 GeoServer' }).selectOption({ label: '시험 GeoServer' });
  await page.getByRole('combobox', { name: '대상 TASTEGEO' }).selectOption({ label: '전환 대상 TASTEGEO' });
  await page.getByRole('button', { name: '점검 시작' }).click();
  await expect(page.getByText(/옮길 설정은 \d+개입니다/)).toBeVisible({ timeout: 300_000 });
  report.check = await page.getByRole('main').innerText();
  save();
  await page.getByRole('button', { name: '다음' }).click();

  const move = page.getByRole('button', { name: /고른 \d+개 옮기기/ });
  await expect(move).toBeEnabled({ timeout: 120_000 });
  await move.click();
  // 옮기는 동안에는 다른 단계로 갈 수 없다.
  const next = page.getByRole('button', { name: '다음' });
  await expect(next).toBeDisabled();
  await expect(next).toBeEnabled({ timeout: 600_000 });
  report.stores = await rows(page, '데이터 저장소');
  save();
  await page.getByRole('button', { name: '다음' }).click();

  await page.getByRole('button', { name: '옮길 설정 확인…' }).click();
  const dialog = page.getByRole('dialog');
  const apply = dialog.getByRole('button', { name: /개 가져오기$/ });
  await expect(apply).toBeEnabled({ timeout: 120_000 });
  report.plan = await dialog.innerText();
  save();
  await apply.click();
  await expect(dialog.getByText(/개 모두 했습니다|못 했습니다/).first()).toBeVisible({ timeout: 600_000 });
  report.applied = await dialog.innerText();
  save();
  await dialog.getByRole('button', { name: '닫기' }).first().click();

  const verify = page.getByRole('button', { name: /레이어 \d+개 확인/ });
  if (!(await verify.isVisible())) await page.getByRole('button', { name: '다음' }).click();
  await verify.click();
  await expect(verify).toBeEnabled({ timeout: 600_000 });
  report.verified = await rows(page, '레이어 확인 결과');
  save();

  // 같은 범위 · 크기로 그린 지도의 화소 차이(채널 차이 합 24 초과의 비율).
  const { servers } = await (await page.request.get('/api/servers')).json() as { servers: Array<{ id: string; name: string }> };
  const id = (name: string) => servers.find((one) => one.name === name)!.id;
  const ids = [id('시험 GeoServer'), id('전환 대상 TASTEGEO')];
  const maps: Record<string, unknown> = {};
  for (const [, layer] of report.verified as string[][]) {
    const side = await (await page.request.get(`/api/compare/layer?server=${encodeURIComponent(ids[0])}&layer=${encodeURIComponent(layer)}`)).json() as CompareSide;
    if (!side.bbox) { maps[layer] = '범위 없음'; continue; }
    const urls = ids.map((server) => compareMapHref(server, layer, side.bbox!, imageSize(side.bbox!)));
    maps[layer] = await page.evaluate(async (list) => {
      const pixels = await Promise.all(list.map(async (url) => {
        const response = await fetch(url);
        const type = response.headers.get('content-type') ?? '';
        if (!response.ok || !type.startsWith('image/')) return `${response.status} ${(await response.text()).replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').slice(0, 300)}`;
        const bitmap = await createImageBitmap(await response.blob());
        const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
        const context = canvas.getContext('2d')!;
        context.drawImage(bitmap, 0, 0);
        return context.getImageData(0, 0, bitmap.width, bitmap.height).data;
      }));
      const [a, b] = pixels;
      if (typeof a === 'string' || typeof b === 'string') return { source: typeof a === 'string' ? a : 'ok', target: typeof b === 'string' ? b : 'ok' };
      let different = 0; let drawn = 0;
      for (let at = 0; at < a.length; at += 4) {
        if (a[at + 3] || b[at + 3]) drawn += 1;
        if (Math.abs(a[at] - b[at]) + Math.abs(a[at + 1] - b[at + 1]) + Math.abs(a[at + 2] - b[at + 2]) + Math.abs(a[at + 3] - b[at + 3]) > 24) different += 1;
      }
      return { drawn, different, ratio: Number((different / (a.length / 4)).toFixed(4)) };
    }, urls);
  }
  report.maps = maps;
  save();
  expect((report.verified as string[][]).filter((row) => row[0] !== '같음')).toEqual([]);
});
