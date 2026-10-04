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
export async function chooseConnection(page: Page): Promise<void> {
  const heading = page.getByRole('heading', { name: '사용할 연결 고르기' });
  if (await heading.isVisible().catch(() => false)) {
    await page.getByRole('main').getByRole('button', { name: /시험 GeoServer/ }).click();
  }
  await expect(page.getByRole('heading', { name: '대시보드' })).toBeVisible();
}
