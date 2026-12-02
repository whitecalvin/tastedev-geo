import path from 'node:path';
import { fileURLToPath } from 'node:url';
import type { NextConfig } from 'next';
import { assertNodeRuntime } from './lib/runtime/node-policy.mjs';

assertNodeRuntime();

const appRoot = path.dirname(fileURLToPath(import.meta.url));

const nextConfig: NextConfig = {
  // 설치본은 Next standalone 을 쓴다 — node 로 server.js 하나를 띄운다(Windows 서비스 · systemd).
  // scripts/prepare-windows-release-payload.ps1 · scripts/build-admin-linux.sh 가 .next/standalone 에
  // .next/static 과 public 을 붙여 설치본의 admin/ 으로 옮긴다(TASTEMAIL 의 webmail 과 같은 꼴).
  output: 'standalone',
  // 확인용 개발 서버(TASTEGEO_ISOLATED_BUILD=1)는 다른 빌드 폴더를 쓴다 — 이미 도는 `next dev`(.next)와 부딪치지 않게(TASTEMAIL 과 같다).
  // 화면 시험(Playwright)은 TASTEGEO_DIST_DIR=.next-e2e 로 또 다른 폴더를 쓴다.
  distDir: process.env.TASTEGEO_DIST_DIR || (process.env.TASTEGEO_ISOLATED_BUILD === '1' ? '.next-verify' : undefined),
  // 이 앱은 자기 node_modules 를 가진다(저장소 꼭대기는 npm 작업 공간이 아니다). 추적 · 묶음의 뿌리를 앱 폴더로 묶어
  // standalone 의 server.js 가 .next/standalone 바로 아래에 오게 한다.
  outputFileTracingRoot: appRoot,
  turbopack: { root: appRoot },
  // 개발 서버가 앱 폴더에 AGENTS.md 를 만들지 않게 한다 — 지침은 저장소 꼭대기 AGENTS.md 하나다.
  agentRules: false,
};

export default nextConfig;
