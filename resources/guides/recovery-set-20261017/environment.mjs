import { spawn, spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, openSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { createHash, pbkdf2Sync } from 'node:crypto';
import { createServer } from 'node:net';
import assert from 'node:assert/strict';
const repo = resolve(import.meta.dirname, '../../..'), root = join(repo, 'resources/verification/recovery-set-20261017');
const previous = join(repo, 'resources/verification/windows-integrated-20261014'), pg = join(previous, 'vendor/pgsql/bin');
mkdirSync(join(root, 'tmp'), { recursive: true });
const env = { ...process.env };
for (const key of Object.keys(env)) if (/^(TASTEGEO|GEOSERVER|POSTGIS|PG|DATABASE|NEXT_PUBLIC|KC_|NODE_OPTIONS)/i.test(key)) delete env[key];
env.TEMP = env.TMP = join(root, 'tmp');
const sha = path => createHash('sha256').update(readFileSync(path)).digest('hex');
const free = port => new Promise((ok, fail) => { const server = createServer(); server.once('error', fail); server.listen(port, '127.0.0.1', () => server.close(ok)); });
function exec(file, args, name) {
  const fd = openSync(join(root, name + '.log'), 'a');
  const result = spawnSync(file, args, { cwd: root, env, windowsHide: true, stdio: ['ignore', fd, fd] });
  assert.equal(result.status, 0, name + ' failed; inspect owned log');
}
if (['fixtures', 'fixtures-resume'].includes(process.argv[2])) {
  if (process.argv[2] === 'fixtures') {
  await free(5590); assert(!existsSync(join(root, 'postgis/PG_VERSION')), 'Existing fixture must not be replaced');
  exec(join(pg, 'initdb.exe'), ['-D', join(root, 'postgis'), '-U', 'geo_set_owner', '-A', 'trust', '--encoding=UTF8', '--no-locale'], 'initdb');
  exec(join(pg, 'pg_ctl.exe'), ['-D', join(root, 'postgis'), '-l', join(root, 'postgis.log'), '-o', '-h 127.0.0.1 -p 5590', '-w', 'start'], 'pg-start');
  } else {
    assert(existsSync(join(root, 'postgis/PG_VERSION')), 'Owned initialized fixture required');
    const status = spawnSync(join(pg, 'pg_ctl.exe'), ['-D', join(root, 'postgis'), 'status'], { env, windowsHide: true, stdio: 'ignore' });
    if (status.status !== 0) { await free(5590); exec(join(pg, 'pg_ctl.exe'), ['-D', join(root, 'postgis'), '-l', join(root, 'postgis.log'), '-o', '-h 127.0.0.1 -p 5590', '-w', 'start'], 'pg-restart'); }
  }
  exec(join(pg, 'psql.exe'), ['-X', '-At', '-h', '127.0.0.1', '-p', '5590', '-U', 'geo_set_owner', '-d', 'postgres', '-c', 'SHOW data_directory;'], 'cluster-ownership');
  assert(readFileSync(join(root, 'cluster-ownership.log'), 'utf8').replaceAll('\\', '/').includes(join(root, 'postgis').replaceAll('\\', '/')), 'Connected cluster must be owned');
  exec(join(pg, 'createdb.exe'), ['-h', '127.0.0.1', '-p', '5590', '-U', 'geo_set_owner', 'geo_set_owner'], 'createdb');
  let sql = readFileSync(join(import.meta.dirname, 'receipt-schema.sql'), 'utf8') + '\n' + readFileSync(join(import.meta.dirname, 'lock-schema.sql'), 'utf8') + '\n' + readFileSync(join(import.meta.dirname,'recovery-schema.sql'),'utf8')+'\n'+"INSERT INTO tastegeo_edit.recovery VALUES(true,'11111111-1111-4111-8111-111111111111');"+'\n'+readFileSync(join(import.meta.dirname,'maintenance-schema.sql'),'utf8')+'CREATE EXTENSION postgis; CREATE SCHEMA qa_publish; CREATE TABLE qa_publish.points (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,name text NOT NULL,geom geometry(Point,4326) NOT NULL); INSERT INTO qa_publish.points(name,geom) VALUES (\'preserved\',ST_SetSRID(ST_MakePoint(127,37),4326)); SELECT current_database(),current_setting(\'data_directory\'),postgis_version();';
  sql += '\n'+readFileSync(join(repo,'apps/admin/docs/RECOVERY_SET_SCHEMA.sql'),'utf8')+'\n'+readFileSync(join(import.meta.dirname,'consistency-schema.sql'),'utf8')+'\n'+readFileSync(join(import.meta.dirname,'minimum-role.sql'),'utf8');
  writeFileSync(join(root, 'fixture.sql'), sql);
  exec(join(pg, 'psql.exe'), ['-X', '-v', 'ON_ERROR_STOP=1', '-h', '127.0.0.1', '-p', '5590', '-U', 'geo_set_owner', '-d', 'geo_set_owner', '-f', join(root, 'fixture.sql')], 'fixture');
  console.log('New owned PostGIS cluster initialized on loopback 5590');
} else if (['apps', 'resume', 'server-refresh', 'admin-refresh'].includes(process.argv[2])) {
  const mode = process.argv[2];
  if(mode==='resume') {
    assert(JSON.parse(readFileSync(join(root,'shutdown-state-readback.json'),'utf8').replace(/^\uFEFF/,'')).pass,'Prior owned shutdown required');
    await free(5590);
    exec(join(pg,'pg_ctl.exe'),['-D',join(root,'postgis'),'-l',join(root,'postgis.log'),'-o','-h 127.0.0.1 -p 5590','-w','start'],'pg-layout-resume');
    exec(join(pg,'psql.exe'),['-X','-At','-h','127.0.0.1','-p','5590','-U','geo_set_owner','-d','geo_set_owner','-c','SHOW data_directory;'],'layout-cluster-ownership');
    assert(readFileSync(join(root,'layout-cluster-ownership.log'),'utf8').replaceAll('\\','/').includes(join(root,'postgis').replaceAll('\\','/')),'Owned cluster required');
  }

  for (const port of mode === 'server-refresh' ? [6910] : mode === 'admin-refresh' ? [3308] : [3308, 6910, 6911]) await free(port);
  for (const dir of ['payload', 'catalog', 'state']) mkdirSync(join(root, dir), { recursive: true });
  const generation = readFileSync(join(root,'generation.txt'),'utf8').trim(), database = readFileSync(join(root,'database.txt'),'utf8').trim();
  assert(/^[a-z_]+$/.test(database));
  const receiptFile = join(root, 'processes.json'), previousReceipt = existsSync(receiptFile) ? JSON.parse(readFileSync(receiptFile)) : undefined;
  if (previousReceipt && !existsSync(join(root, 'processes-first.json'))) writeFileSync(join(root, 'processes-first.json'), JSON.stringify(previousReceipt, null, 2));
  const native = join(root, mode !== 'apps' && existsSync(join(root,'payload/tastegeo-server-json-cast.exe')) ? 'payload/tastegeo-server-json-cast.exe' : 'payload/tastegeo-server.exe');
  if (mode === 'apps') { assert(!existsSync(native), 'Preserve existing Native snapshot'); cpSync(join(repo, 'target/release/tastegeo-server.exe'), native); }
  if(mode==='resume') assert(previousReceipt.nativeSha256===sha(native),'Reuse same verified Native');
  const processes = previousReceipt?.processes ?? [];
  function launch(name, file, args, cwd, settings) {
    const child = spawn(file, args, { cwd, env: { ...env, ...settings }, windowsHide: true, detached: true, stdio: ['ignore', openSync(join(root, name + '.log'), 'a'), openSync(join(root, name + '.error.log'), 'a')] });
    child.unref(); const index = processes.findIndex(item => item.name === name); if (index >= 0) processes.splice(index, 1); processes.push({ name, file, args, pid: child.pid, cwd });
  }
  if (mode !== 'admin-refresh') launch('server', native, [], root, { GEOSERVER_DATA_DIR: join(root, 'catalog'), GEOSERVER_RS_STATE_PATH: join(root, 'state/native.json'), GEOSERVER_RS_LISTEN_ADDRESS: '127.0.0.1:6910', GEOSERVER_RS_BEARER_TOKEN: 'isolated-publish-reader-only-0123456789', GEOSERVER_RS_ADMIN_BEARER_TOKEN: 'isolated-publish-admin-only-0123456789', TASTEGEO_EDIT_RECOVERY_GENERATION:generation, TASTEGEO_EDIT_RECOVERY_SET_SHA256:existsSync(join(root,'anchor.txt'))?readFileSync(join(root,'anchor.txt'),'utf8').trim():'', POSTGIS_URL: 'postgresql://geo_set_app@127.0.0.1:5590/'+database+'?sslmode=disable'+(existsSync(join(root,'connection-variant.txt'))&&readFileSync(join(root,'connection-variant.txt'),'utf8').trim()==='changed'?'&application_name=coverage_changed':''), COVERAGE_POSTGIS_URL:'postgresql://geo_set_app@127.0.0.1:5590/'+database+'?sslmode=disable'+(existsSync(join(root,'connection-variant.txt'))&&readFileSync(join(root,'connection-variant.txt'),'utf8').trim()==='changed'?'&application_name=coverage_changed':''), GEOSERVER_RS_LOCK_SCHEMA:'edit_locks', GEOSERVER_RS_LOCK_PREFIX:'qa' });
  if (mode === 'apps' || mode === 'resume') launch('proxy', process.execPath, [join(import.meta.dirname, 'proxy.mjs')], root, {});
  if (mode !== 'server-refresh') {
  const app = join(repo, 'apps/admin'), dist = '.runtime/recovery-set-20261017', build = join(app, dist), standalone = join(build, 'standalone');
  cpSync(join(build, 'static'), join(standalone, dist, 'static'), { recursive: true }); cpSync(join(app, 'public'), join(standalone, 'public'), { recursive: true }); cpSync(join(standalone, 'server.js'), join(standalone, 'server.cjs'));
  const salt = Buffer.from('isolated-rest-publication-salt'), password = 'isolated-publish-password-only-0123456789';
  const passwordHash = ['pbkdf2-sha256', '100000', salt.toString('base64url'), pbkdf2Sync(password, salt, 100000, 32, 'sha256').toString('base64url')].join(':');
  const stamp = new Date().toISOString();
  if (mode === 'apps') writeFileSync(join(root, 'state/users.json'), JSON.stringify({ users: ['viewer', 'editor', 'other', 'operator'].map(role => ({ id: 'publish-' + role, username: 'publish-' + role, displayName: 'Publication fixture ' + role, role: role === 'operator' ? 'admin' : role === 'other' ? 'editor' : role, passwordHash, disabled: false, createdAt: stamp, updatedAt: stamp })) }));
  launch('admin', process.execPath, [join(standalone, 'server.cjs')], standalone, { NODE_ENV: 'production', PORT: '3308', HOSTNAME: 'localhost', NEXT_TELEMETRY_DISABLED: '1', NEXT_PUBLIC_SITE_URL: 'http://localhost:3308', TASTEGEO_ADMIN_ALERTS: 'off', TASTEGEO_ANNOUNCEMENTS: '0', TASTEGEO_ADMIN_USERNAME: 'publish-admin', TASTEGEO_ADMIN_PASSWORD_HASH: passwordHash, TASTEGEO_ADMIN_SESSION_SECRET: 'isolated-publish-session-only-0123456789-abcdefghij', TASTEGEO_ADMIN_SESSION_TTL_SECONDS: '3600', TASTEGEO_OIDC_ISSUER: '', TASTEGEO_OIDC_CLIENT_ID: '', TASTEGEO_OIDC_CLIENT_SECRET: '', TASTEGEO_ADMIN_CREDENTIALS_FILE: join(root, 'state/credentials'), TASTEGEO_ADMIN_EDIT_OPERATIONS_DIR: existsSync(join(root,'admissions-directory.txt')) ? readFileSync(join(root,'admissions-directory.txt'),'utf8').trim() : join(root,'state/edit-operations'), TASTEGEO_ADMIN_USERS_FILE: join(root, 'state/users.json'), TASTEGEO_ADMIN_SERVERS_FILE: join(root, 'state/servers.json'), TASTEGEO_ADMIN_PUBLICATIONS_DIR: join(root, 'state/publications'), TASTEGEO_AUDIT_FILE: join(root, 'state/audit.jsonl'), TASTEGEO_BASE_URL: 'http://127.0.0.1:6911', TASTEGEO_SERVER_NAME: '발행 격리 서버', TASTEGEO_SERVER_KIND: 'tastegeo', TASTEGEO_AUTH_MODE: 'bearer', TASTEGEO_BEARER_TOKEN: 'isolated-publish-admin-only-0123456789' });
  }
  const activeNative = processes.find(item => item.name === 'server').file, activeAdmin = processes.find(item => item.name === 'admin').args[0];
  writeFileSync(join(root, 'processes.json'), JSON.stringify({ processes, nativeSha256: sha(activeNative), nativeVersion: '0.2.11', lockBackend:'PostGIS edit_locks.qa', adminEntry: activeAdmin, adminEntrySha256: existsSync(activeAdmin) ? sha(activeAdmin) : previousReceipt.adminEntrySha256, operationalDataUsed: false, generation, database }, null, 2));
  console.log(mode==='server-refresh'?'Owned Server refreshed on 6910':mode==='admin-refresh'?'Owned Admin refreshed on 3308':'Owned Server/Admin started on 6910/3308');
} else throw Error('fixtures or apps required');
