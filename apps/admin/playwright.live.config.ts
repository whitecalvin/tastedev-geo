import { defineConfig } from '@playwright/test';
import base from './playwright.config';

// 실제 서버로 하는 전환 시험 — 격리해서 띄운 GeoServer(LIVE_GEOSERVER) → 빈 TASTEGEO(LIVE_TASTEGEO · LIVE_TASTEGEO_TOKEN).
// 대상에 쓰므로 운영 서버 주소를 넣지 않는다. 실행: npx playwright test -c playwright.live.config.ts
const next = [base.webServer ?? []].flat()[1];
if (!process.env.LIVE_GEOSERVER || !process.env.LIVE_TASTEGEO) throw new Error('LIVE_GEOSERVER and LIVE_TASTEGEO are required');

export default defineConfig({
  ...base,
  testDir: './tests/live',
  timeout: 1_200_000,
  webServer: [{
    ...next,
    env: {
      ...next.env,
      TASTEGEO_SERVER_NAME: '시험 GeoServer',
      TASTEGEO_BASE_URL: process.env.LIVE_GEOSERVER,
      TASTEGEO_USERNAME: process.env.LIVE_GEOSERVER_USER ?? 'admin',
      TASTEGEO_PASSWORD: process.env.LIVE_GEOSERVER_PASSWORD ?? 'geoserver',
      TASTEGEO_REQUEST_TIMEOUT_MS: '60000',
    },
  }],
});
