import { spawn } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, writeFileSync, openSync } from 'node:fs';
import { createHash, pbkdf2Sync } from 'node:crypto';
import { join, resolve } from 'node:path';
import { createServer } from 'node:net';
import assert from 'node:assert/strict';
const repo = resolve(import.meta.dirname, '../../..'), root = join(repo, 'resources/verification/rest-help-20261015');
const sha = file => createHash('sha256').update(readFileSync(file)).digest('hex');
for (const port of [3263, 6863]) await new Promise((ok, fail) => { const server = createServer(); server.once('error', fail); server.listen(port, '127.0.0.1', () => server.close(ok)); });
const env = { ...process.env };
for (const key of Object.keys(env)) if (/^(TASTEGEO|GEOSERVER|POSTGIS|PG|DATABASE|NEXT_PUBLIC|KC_|NODE_OPTIONS)/i.test(key)) delete env[key];
env.TEMP = env.TMP = join(root, 'tmp');
for (const directory of ['tmp', 'catalog', 'state']) mkdirSync(join(root, directory), { recursive: true });
const native = join(repo, 'resources/verification/windows-integrated-20261014/payload/tastegeo-server.exe');
assert.equal(sha(native), 'e23525f234b5283f093296960e3318fbee234a10a4fac488726d9c5a532b0d0c');
const processes = [];
function launch(name, file, args, cwd, settings) {
  const child = spawn(file, args, { cwd, env: { ...env, ...settings }, windowsHide: true, detached: true, stdio: ['ignore', openSync(join(root, name + '.log'), 'a'), openSync(join(root, name + '.error.log'), 'a')] });
  child.unref(); processes.push({ name, pid: child.pid, file, args, cwd });
}
launch('server', native, [], root, { GEOSERVER_DATA_DIR: join(root, 'catalog'), GEOSERVER_RS_STATE_PATH: join(root, 'state/native.json'), GEOSERVER_RS_LISTEN_ADDRESS: '127.0.0.1:6863', GEOSERVER_RS_BEARER_TOKEN: 'isolated-rest-reader-only-0123456789', GEOSERVER_RS_ADMIN_BEARER_TOKEN: 'isolated-rest-admin-only-0123456789' });
const app = join(repo, 'apps/admin'), dist = process.argv[2] || '.runtime/rest-help-20261015', build = join(app, dist), standalone = join(build, 'standalone');
cpSync(join(build, 'static'), join(standalone, dist, 'static'), { recursive: true });
cpSync(join(app, 'public'), join(standalone, 'public'), { recursive: true });
cpSync(join(standalone, 'server.js'), join(standalone, 'server.cjs'));
const salt = Buffer.from('isolated-rest-help-salt');
const passwordHash = ['pbkdf2-sha256', '100000', salt.toString('base64url'), pbkdf2Sync('isolated-rest-password-only-0123456789', salt, 100000, 32, 'sha256').toString('base64url')].join(':');
const stamp = new Date().toISOString();
writeFileSync(join(root, 'state/users.json'), JSON.stringify({ users: ['viewer', 'editor'].map(role => ({ id: 'rest-' + role, username: 'rest-' + role, displayName: 'REST fixture ' + role, role, passwordHash, disabled: false, createdAt: stamp, updatedAt: stamp })) }));
launch('admin', process.execPath, [join(standalone, 'server.cjs')], standalone, { PORT: '3263', HOSTNAME: 'localhost', NODE_ENV: 'production', NEXT_TELEMETRY_DISABLED: '1', NEXT_PUBLIC_SITE_URL: 'http://localhost:3263', TASTEGEO_ADMIN_USERNAME: 'rest-admin', TASTEGEO_ADMIN_PASSWORD_HASH: passwordHash,
  TASTEGEO_ADMIN_SESSION_SECRET: 'isolated-rest-help-session-only-0123456789-abcdefghij', TASTEGEO_ADMIN_SESSION_TTL_SECONDS: '1800', TASTEGEO_ADMIN_CREDENTIALS_FILE: join(root, 'state/credentials'), TASTEGEO_ADMIN_USERS_FILE: join(root, 'state/users.json'), TASTEGEO_ADMIN_SERVERS_FILE: join(root, 'state/servers.json'), TASTEGEO_AUDIT_FILE: join(root, 'state/audit.jsonl'), TASTEGEO_ADMIN_ALERTS: 'off', TASTEGEO_ANNOUNCEMENTS: '0', TASTEGEO_BASE_URL: 'http://127.0.0.1:6863', TASTEGEO_SERVER_NAME: 'REST 도움말 격리 서버', TASTEGEO_SERVER_KIND: 'tastegeo', TASTEGEO_AUTH_MODE: 'bearer', TASTEGEO_BEARER_TOKEN: 'isolated-rest-admin-only-0123456789' });
writeFileSync(join(root, 'processes.json'), JSON.stringify({ processes, nativeSha256: sha(native), nativeBaselineVersion: '0.2.4', adminVersion: '0.2.6', adminEntrySha256: sha(join(standalone, 'server.js')), ownedOnly: true }, null, 2));
console.log('Owned native Server and current production Admin started');
