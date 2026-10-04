import { expect, type Page } from '@playwright/test';

// 화면 시험 공통 — 시험 서버(playwright.config.ts)의 주소 · 계정과 자주 쓰는 흐름.
export const E2E_PORT = 3197;
export const MOCK_PORT = 6799;
export const E2E_ADMIN = 'e2e-admin';
/** 이 시험 서버에서만 쓰는 비밀번호(임시 폴더 · 127.0.0.1). */
export const E2E_PASSWORD = 'e2e-only-password-0123456789';

export async function login(page: Page, username = E2E_ADMIN, password = E2E_PASSWORD): Promise<void> {
  await page.goto('/login');
  await page.getByLabel('관리자 아이디').fill(username);
  await page.getByLabel('비밀번호').fill(password);
  await page.getByRole('button', { name: '로그인', exact: true }).click();
  await page.waitForURL(/\/admin\//);
}

/** 연결을 고르기 전이면 첫 화면에서 시험 GeoServer 를 고른다. */
export async function chooseConnection(page: Page, names = { choose: '사용할 연결 고르기', dashboard: '대시보드' }): Promise<void> {
  const heading = page.getByRole('heading', { name: names.choose });
  const dashboard = page.getByRole('heading', { name: names.dashboard });
  // 둘 가운데 하나가 그려질 때까지 기다린 뒤 고른다(바로 묻으면 그리기 전이라 고르기를 건너뛴다).
  await expect(heading.or(dashboard)).toBeVisible();
  if (await heading.isVisible()) {
    // 첫 컴파일 직후에는 그림이 먼저 오고 누름 처리가 늦게 붙는다 — 대시보드가 뜰 때까지 다시 누른다.
    await expect(async () => {
      if (await heading.isVisible()) await page.getByRole('main').getByRole('button', { name: /시험 GeoServer/ }).click();
      await expect(dashboard).toBeVisible({ timeout: 3_000 });
    }).toPass({ timeout: 60_000 });
  }
  await expect(dashboard).toBeVisible();
}
