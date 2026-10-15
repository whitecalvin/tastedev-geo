import { spawnSync } from 'node:child_process';
import { mkdirSync, openSync, readFileSync, writeFileSync, existsSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { createHash } from 'node:crypto';
const repo = resolve(import.meta.dirname, '../../..'), root = join(repo, 'resources/verification/rest-publication-20261015');
mkdirSync(join(root, 'tmp'), { recursive: true });
const env = { ...process.env, TEMP: join(root, 'tmp'), TMP: join(root, 'tmp'), NEXT_TELEMETRY_DISABLED: '1', TASTEGEO_DIST_DIR: '.runtime/rest-publication-20261015' };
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
} else if (process.argv[2] === 'admin-resume') {
  env.TASTEGEO_DIST_DIR = '.runtime/rest-publication-final-20261015';
  run('publication-unit-resume', node, ['--import', 'tsx', '--test', 'tests/publication.test.ts'], app);
  run('admin-lint-changed', node, ['node_modules/eslint/bin/eslint.js', 'components/rest-publication-help.tsx', 'lib/help/publication-store.ts'], app);
  run('admin-production-final', node, ['node_modules/next/dist/bin/next', 'build', '--webpack'], app);
} else if (process.argv[2] === 'admin-verify-resume') {
  env.TASTEGEO_DIST_DIR = '.runtime/rest-publication-complete-20261015';
  run('publication-verification-unit', node, ['--import', 'tsx', '--test', 'tests/publication.test.ts'], app);
  run('publication-verification-lint', node, ['node_modules/eslint/bin/eslint.js', 'lib/help/publication-runner.ts', 'tests/publication.test.ts'], app);
  run('admin-production-complete', node, ['node_modules/next/dist/bin/next', 'build', '--webpack'], app);
} else if (process.argv[2] === 'connection-admin') {
  env.TASTEGEO_DIST_DIR = '.runtime/rest-publication-connection-20261015';
  run('publication-connection-unit', node, ['--import', 'tsx', '--test', 'tests/publication.test.ts', 'tests/rest-help.test.ts'], app);
  run('publication-connection-lint', node, ['node_modules/eslint/bin/eslint.js', 'lib/help/publication.ts', 'lib/help/publication-runner.ts', 'tests/publication.test.ts'], app);
  run('admin-production-connection', node, ['node_modules/next/dist/bin/next', 'build', '--webpack'], app);
} else if (process.argv[2] === 'connection-native') {
  run('datastore-debug', cargo, ['test', '-p', 'tastegeo-server', '--lib', 'rest_datastore'], repo);
  run('datastore-clippy', cargo, ['clippy', '-p', 'tastegeo-server', '--all-targets', '--', '-D', 'warnings'], repo);
  run('datastore-release', cargo, ['test', '-p', 'tastegeo-server', '--lib', '--release', 'rest_datastore'], repo);
  run('server-release-connection-build', cargo, ['build', '-p', 'tastegeo-server', '--release'], repo);
} else if (process.argv[2] === 'native-resume') {
  for (const name of ['disconnected_http_client_is_bounded_by_stream_deadline', 'graceful_shutdown_completes_server_task', 'jwt_bearer_tokens_sign_users_in']) run('debug-resume-' + name, cargo, ['test', '-p', 'tastegeo-server', '--lib', 'tests::' + name, '--', '--exact'], repo);
  run('server-clippy', cargo, ['clippy', '-p', 'tastegeo-server', '--all-targets', '--', '-D', 'warnings'], repo);
  run('server-release-test', cargo, ['test', '-p', 'tastegeo-server', '--release'], repo);
  run('server-release-build', cargo, ['build', '-p', 'tastegeo-server', '--release'], repo);
} else if (process.argv[2] === 'native') {
  run('server-debug', cargo, ['test', '-p', 'tastegeo-server'], repo);
  run('server-clippy', cargo, ['clippy', '-p', 'tastegeo-server', '--all-targets', '--', '-D', 'warnings'], repo);
  run('server-release-test', cargo, ['test', '-p', 'tastegeo-server', '--release'], repo);
  run('server-release-build', cargo, ['build', '-p', 'tastegeo-server', '--release'], repo);
} else throw Error('admin or native required');
