import { pbkdf2Sync } from 'node:crypto';
import { rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { defineConfig, devices } from '@playwright/test';
import { E2E_ADMIN, E2E_PASSWORD, E2E_PORT, MOCK_PORT } from './tests/e2e/fixtures';

// 화면 시험 — 가짜 GeoServer(tests/e2e/mock-geoserver.mjs)와 따로 띄운 `next dev`(.next-e2e, 포트 3197)로 브라우저 흐름을 본다.
// 실행: npx playwright test (처음 한 번 npx playwright install chromium). 이미 도는 개발 서버(.next)와 부딪치지 않는다.
// 계정 · 연결 · 감사 파일은 임시 폴더에 두고 시험을 시작할 때 비운다. 시험 비밀번호는 이 시험 서버에서만 쓴다.

const state = join(tmpdir(), 'tastegeo-admin-e2e');
if (!process.env.TEST_WORKER_INDEX) rmSync(state, { recursive: true, force: true });

const salt = Buffer.from('tastegeo-e2e-salt');
const hash = ['pbkdf2-sha256', '100000', salt.toString('base64url'), pbkdf2Sync(E2E_PASSWORD, salt, 100_000, 32, 'sha256').toString('base64url')].join(':');

export default defineConfig({
  testDir: './tests/e2e',
  timeout: 60_000,
  expect: { timeout: 15_000 },
  fullyParallel: false,
  workers: 1,
  reporter: [['list']],
  use: { baseURL: `http://localhost:${E2E_PORT}`, locale: 'ko-KR', ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } },
  projects: [{ name: 'chromium', use: { browserName: 'chromium' } }],
  webServer: [
    {
      command: 'node tests/e2e/mock-geoserver.mjs',
      url: `http://127.0.0.1:${MOCK_PORT}/geoserver/missing`,
      env: { E2E_MOCK_PORT: String(MOCK_PORT) },
      reuseExistingServer: false,
      ignoreHTTPSErrors: true,
      timeout: 20_000,
    },
    {
      command: `node node_modules/next/dist/bin/next dev -p ${E2E_PORT} -H localhost`,
      url: `http://localhost:${E2E_PORT}/login`,
      reuseExistingServer: false,
      timeout: 180_000,
      env: {
        TASTEGEO_DIST_DIR: '.next-e2e',
        NEXT_TELEMETRY_DISABLED: '1',
        NEXT_PUBLIC_SITE_URL: `http://localhost:${E2E_PORT}`,
        TASTEGEO_ANNOUNCEMENTS: '0',
        TASTEGEO_ADMIN_USERNAME: E2E_ADMIN,
        TASTEGEO_ADMIN_PASSWORD_HASH: hash,
        TASTEGEO_ADMIN_SESSION_SECRET: 'tastegeo-e2e-session-secret-0123456789-abcdefghij',
        TASTEGEO_ADMIN_DISPLAY_NAME: '시험 관리자',
        TASTEGEO_ADMIN_CREDENTIALS_FILE: join(state, 'credentials'),
        TASTEGEO_ADMIN_SERVERS_FILE: join(state, 'servers.json'),
        TASTEGEO_SERVER_NAME: '시험 GeoServer',
        TASTEGEO_SERVER_KIND: 'geoserver',
        TASTEGEO_BASE_URL: `http://127.0.0.1:${MOCK_PORT}/geoserver`,
        TASTEGEO_AUTH_MODE: 'basic',
        TASTEGEO_USERNAME: 'admin',
        TASTEGEO_PASSWORD: 'geoserver',
        TASTEGEO_REQUEST_TIMEOUT_MS: '5000',
      },
    },
  ],
});
