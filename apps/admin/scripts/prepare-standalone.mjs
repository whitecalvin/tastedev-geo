import { cpSync, existsSync, mkdirSync } from 'node:fs';
import { resolve } from 'node:path';

const projectRoot = resolve(import.meta.dirname, '..');
const standaloneRoot = resolve(projectRoot, '.next', 'standalone');

if (!existsSync(resolve(standaloneRoot, 'server.js'))) {
  throw new Error('Next.js standalone server was not generated. Check output: standalone in next.config.ts.');
}

mkdirSync(resolve(standaloneRoot, '.next'), { recursive: true });
cpSync(resolve(projectRoot, '.next', 'static'), resolve(standaloneRoot, '.next', 'static'), { recursive: true, force: true });
cpSync(resolve(projectRoot, 'public'), resolve(standaloneRoot, 'public'), { recursive: true, force: true });

// macOS 앱은 이 폴더를 그대로 담는다. 첫 실행 준비(scripts/start-macos.mjs) · 라이선스 · 샘플 데이터를 함께 넣는다.
if (process.platform === 'darwin') {
  for (const name of ['start-macos.mjs', 'hash-admin-password.mjs']) {
    cpSync(resolve(projectRoot, 'scripts', name), resolve(standaloneRoot, 'scripts', name), { force: true });
  }
  for (const name of ['LICENSE.md', 'NOTICE.md']) cpSync(resolve(projectRoot, '..', '..', name), resolve(standaloneRoot, name), { force: true });
  cpSync(resolve(projectRoot, '..', '..', 'packaging', 'sample-data'), resolve(standaloneRoot, 'sample-data'), { recursive: true, force: true });
}

console.log('Prepared .next/standalone with public and static assets.');
