import { test, expect } from '@playwright/test';
import { login, chooseConnection } from './fixtures';

test('0.2.2: interrupted upstream save keeps the pending feature edit', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await page.goto('/admin/catalog/layers/view?workspace=topp&name=layers-1');
  await expect(async () => {
    await page.getByRole('button', { name: '피처 편집' }).click();
    await expect(page.getByRole('button', { name: '편집 끝내기' })).toBeVisible({ timeout: 1000 });
  }).toPass();
  await expect(page.getByText('지도 범위의 피처 2개')).toBeVisible();
  const box = await page.getByLabel('topp:layers-1 지도').boundingBox();
  if (!box) throw new Error('map has no box');
  await expect(async () => {
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    await expect(page.getByRole('heading', { name: '피처 layers-1.1' })).toBeVisible({ timeout: 1000 });
  }).toPass();
  await page.getByLabel(/^name/).fill('__truncated_save__');
  await page.getByRole('button', { name: '속성 적용' }).click();
  const pending = page.getByRole('list', { name: '저장 대기 목록' });
  await expect(pending).toContainText('layers-1.1');
  const saved = page.waitForResponse((response) => response.url().endsWith('/api/tastegeo/features/transaction'));
  await page.getByRole('button', { name: '저장', exact: true }).click();
  expect((await saved).status()).toBe(409);
  await expect(page.getByRole('region', { name: '지도' }).getByRole('alert')).toContainText('서버의 응답을 읽지 못했습니다.');
  await expect(pending).toContainText('layers-1.1');
  await expect(page.getByText(/저장했습니다/)).toHaveCount(0);
});
