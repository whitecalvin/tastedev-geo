import { spawnSync } from 'node:child_process';
import { mkdirSync, openSync, readFileSync, writeFileSync, existsSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { createHash } from 'node:crypto';
const repo = resolve(import.meta.dirname, '../../..'), root = join(repo, 'resources/verification/rest-publication-recovery-20261015');
mkdirSync(join(root, 'tmp'), { recursive: true });
const env = { ...process.env, TEMP: join(root, 'tmp'), TMP: join(root, 'tmp'), NEXT_TELEMETRY_DISABLED: '1', TASTEGEO_DIST_DIR: '.runtime/rest-publication-recovery-20261015' };
const recordsPath = join(root, 'gates.json');
function run(name, file, args, cwd) {
  const path = join(root, name + '.log'), started = new Date().toISOString(), fd = openSync(path, 'w');
  const result = spawnSync(file, args, { cwd, env, windowsHide: true, stdio: ['ignore', fd, fd] });
  const records = existsSync(recordsPath) ? JSON.parse(readFileSync(recordsPath)) : [];
  records.push({ name, file, args, cwd, started, ended: new Date().toISOString(), exit: result.status, sha256: createHash('sha256').update(readFileSync(path)).digest('hex') });
  writeFileSync(recordsPath, JSON.stringify(records, null, 2));
  console.log(name + '=' + result.status);
  if (result.status !== 0) process.exit(result.status ?? 1);
}
const app = join(repo, 'apps/admin'), node = process.execPath;
const cargo = join(process.env.USERPROFILE, '.cargo/bin/cargo.exe');

if (process.argv[2] === 'admin') {
  run('admin-unit', node, ['--import', 'tsx', '--test', 'tests/*.test.ts'], app);
  run('admin-server-unit', node, ['--conditions=react-server', '--import', 'tsx', '--test', 'tests/server/*.test.ts'], app);
  run('admin-lint', node, ['node_modules/eslint/bin/eslint.js', '.', '--ignore-pattern', '.runtime', '--ignore-pattern', '.next', '--ignore-pattern', '.next-verify', '--ignore-pattern', '.next-e2e', '--ignore-pattern', 'test-results', '--ignore-pattern', 'playwright-report'], app);
  run('admin-production', node, ['node_modules/next/dist/bin/next', 'build', '--webpack'], app);
} else if (process.argv[2] === 'native-resume') {
  run('server-debug-new', cargo, ['test', '-p', 'tastegeo-server', '--lib', 'publication_recovery'], repo);
  run('server-debug-failed', cargo, ['test', '-p', 'tastegeo-server', '--lib', 'shared_state_file_refuses_saves_over_unseen_revisions'], repo);
  run('server-debug-bins', cargo, ['test', '-p', 'tastegeo-server', '--bins'], repo);
  run('server-clippy', cargo, ['clippy', '-p', 'tastegeo-server', '--all-targets', '--', '-D', 'warnings'], repo);
  run('server-release-tests', cargo, ['test', '-p', 'tastegeo-server', '--release'], repo);
  run('server-release-build', cargo, ['build', '-p', 'tastegeo-server', '--release'], repo);
 } else if (process.argv[2] === 'admin-final') {
 env.TASTEGEO_DIST_DIR = '.runtime/rest-publication-recovery-final-20261015';
 run('admin-publication-final-test', node, ['--import','tsx','--test','tests/publication.test.ts','tests/rest-help.test.ts'], app);
 run('admin-publication-final-lint', node, ['node_modules/eslint/bin/eslint.js','lib/help/publication-store.ts'], app);
 run('admin-production-final', node, ['node_modules/next/dist/bin/next','build','--webpack'], app);
 } else if (process.argv[2] === 'native-final') {
 run('server-clippy-final', cargo, ['clippy','-p','tastegeo-server','--all-targets','--','-D','warnings'], repo);
 run('server-release-tests', cargo, ['test','-p','tastegeo-server','--release'], repo);
 run('server-release-build', cargo, ['build','-p','tastegeo-server','--release'], repo);
} else if (process.argv[2] === 'receipt-native') {
 run('receipt-debug', cargo, ['test','-p','tastegeo-server','--lib','publication_recovery'], repo);
 run('receipt-clippy', cargo, ['clippy','-p','tastegeo-server','--all-targets','--','-D','warnings'], repo);
 run('receipt-release', cargo, ['test','-p','tastegeo-server','--lib','--release','publication_recovery'], repo);
 run('receipt-native-build', cargo, ['build','-p','tastegeo-server','--release'], repo);
} else if (process.argv[2] === 'receipt-admin') {
 env.TASTEGEO_DIST_DIR = '.runtime/rest-publication-recovery-receipt-20261015';
 run('receipt-admin-test', node, ['--import','tsx','--test','tests/publication.test.ts','tests/rest-help.test.ts'], app);
 run('receipt-admin-lint', node, ['node_modules/eslint/bin/eslint.js','lib/help/publication-runner.ts','app/api/help/publication/route.ts','tests/publication.test.ts'], app);
 run('receipt-admin-build', node, ['node_modules/next/dist/bin/next','build','--webpack'], app);
} else if (process.argv[2] === 'ui-final') {
 env.TASTEGEO_DIST_DIR = '.runtime/rest-publication-recovery-complete-20261015';
 run('publication-ui-lint', node, ['node_modules/eslint/bin/eslint.js','components/rest-publication-help.tsx'], app);
 run('publication-complete-build', node, ['node_modules/next/dist/bin/next','build','--webpack'], app);
} else if (process.argv[2] === 'native-lint-resume') {
 run('native-complete-clippy', cargo, ['clippy','-p','tastegeo-server','--all-targets','--','-D','warnings'], repo);
 run('native-complete-release', cargo, ['test','-p','tastegeo-server','--lib','--release','publication_recovery'], repo);
 run('native-complete-build', cargo, ['build','-p','tastegeo-server','--release'], repo);
} else throw Error('unknown mode');
