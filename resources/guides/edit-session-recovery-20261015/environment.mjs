import { spawn, spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync, openSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { createHash, pbkdf2Sync } from 'node:crypto';
import assert from 'node:assert/strict';

const repo = resolve(import.meta.dirname, '../../..');
const root = join(repo, 'resources/verification/edit-session-recovery-20261015');
const previous = join(repo, 'resources/verification/windows-integrated-20261014');
const sha = file => createHash('sha256').update(readFileSync(file)).digest('hex');
const env = { ...process.env };
for (const key of Object.keys(env)) if (/^(TASTEGEO|GEOSERVER|POSTGIS|PG|DATABASE|NEXT_PUBLIC|KC_|NODE_OPTIONS)/.test(key)) delete env[key];
env.TEMP = env.TMP = join(root, 'tmp');
const pg = join(previous, 'vendor/pgsql/bin');
const exec = (file, args, name) => {
  const log = openSync(join(root, name + '.log'), 'a');
  const out = spawnSync(file, args, { env, cwd: root, windowsHide: true, stdio: ['ignore', log, log] });
  if (out.status !== 0) throw Error(`${name} failed (${out.status}); inspect owned log`);
  return readFileSync(join(root, name + '.log'), 'utf8');
};
const processes = existsSync(join(root, 'processes.json')) ? JSON.parse(readFileSync(join(root, 'processes.json'))) : [];
const launch = (name, file, args, cwd, settings) => {
  const child = spawn(file, args, { cwd, env: { ...env, ...settings }, windowsHide: true, detached: true, windowsVerbatimArguments: file.toLowerCase().endsWith('cmd.exe'),
    stdio: ['ignore', openSync(join(root, name + '.log'), 'a'), openSync(join(root, name + '.error.log'), 'a')] });
  child.unref(); processes.push({ name, pid: child.pid, file, cwd });
  if (name === 'idp') child.on('exit', code => { if (code === 10) launch(name, file, ['-Dkc.config.built=true', ...args], cwd, settings); });
  writeFileSync(join(root, 'processes.json'), JSON.stringify(processes, null, 2));
};

mkdirSync(join(root, 'tmp'), { recursive: true });
const mode = process.argv[2];
if (mode === 'fixtures' || mode === 'fixtures-resume' || mode === 'idp') {
  if (mode !== 'idp') {
  if (mode === 'fixtures') {
  assert(!existsSync(join(root, 'postgis/PG_VERSION')), 'Do not overwrite an existing fixture');
  exec(join(pg, 'initdb.exe'), ['-D', join(root, 'postgis'), '-U', 'geo_draft', '-A', 'trust', '--encoding=UTF8', '--no-locale'], 'initdb');
  exec(join(pg, 'pg_ctl.exe'), ['-D', join(root, 'postgis'), '-l', join(root, 'postgis.log'), '-o', '-h 127.0.0.1 -p 5561', '-w', 'start'], 'pg-start');
  } else assert(existsSync(join(root, 'postgis/PG_VERSION')), 'Owned initialized cluster required');
  exec(join(pg, 'createdb.exe'), ['-h', '127.0.0.1', '-p', '5561', '-U', 'geo_draft', 'geo_draft'], 'createdb');
  const sql = readFileSync(join(previous, 'fixture.sql'), 'utf8');
  writeFileSync(join(root, 'fixture.sql'), sql);
  exec(join(pg, 'psql.exe'), ['-X', '-v', 'ON_ERROR_STOP=1', '-h', '127.0.0.1', '-p', '5561', '-U', 'geo_draft', '-d', 'geo_draft', '-f', join(root, 'fixture.sql')], 'fixture');
  }
  const idp = join(root, 'idp');
  if (mode !== 'idp') {
  cpSync(join(previous, 'idp/keycloak-26.8.1'), idp, { recursive: true, filter: source => !source.startsWith(join(previous, 'idp/keycloak-26.8.1/data')) });
  mkdirSync(join(idp, 'data/import'), { recursive: true });
  const realm = JSON.parse(readFileSync(join(previous, 'idp/keycloak-26.8.1/data/import/realm.json')));
  realm.realm = 'tastegeo-draft';
  for (const client of realm.clients) if (client.clientId === 'tastegeo-admin') client.redirectUris = ['http://localhost:3261/api/auth/oidc/callback'];
  writeFileSync(join(idp, 'data/import/realm.json'), JSON.stringify(realm));
  }
  const jdkRoot = join(repo, 'resources/verification/sso-gap-20261014/jdk');
  const { readdirSync } = await import('node:fs');
  const javaHome = join(jdkRoot, readdirSync(jdkRoot).find(name => name.startsWith('jdk')));
  // Same launcher properties as vendor kc.bat, without cmd pipeline handle inheritance.
  launch('idp', join(javaHome, 'bin/java.exe'), ['-Xms128m', '-Xmx512m', '-Djava.util.concurrent.ForkJoinPool.common.threadFactory=io.quarkus.bootstrap.forkjoin.QuarkusForkJoinWorkerThreadFactory', '-Djava.util.logging.manager=org.jboss.logmanager.LogManager', '-Dquarkus-log-max-startup-records=10000', '-Dpicocli.disable.closures=true', '-Dkc.home.dir=' + idp, '-Djboss.server.config.dir=' + join(idp, 'conf'), '-Dkeycloak.theme.dir=' + join(idp, 'themes'), '-cp', join(idp, 'lib/quarkus-run.jar'), 'io.quarkus.bootstrap.runner.QuarkusEntryPoint', 'start-dev', '--http-host=127.0.0.1', '--http-port=8561', '--http-management-host=127.0.0.1', '--http-management-port=8562', '--hostname=http://127.0.0.1:8561', '--db=dev-file', '--import-realm'], idp,
    { JAVA_HOME: javaHome, Path: javaHome + '/bin;' + (env.Path ?? env.PATH), JAVA_OPTS_APPEND: '-Xms128m -Xmx512m', KC_BOOTSTRAP_ADMIN_USERNAME: 'isolated-root', KC_BOOTSTRAP_ADMIN_PASSWORD: 'isolated-bootstrap-only-0123456789' });
  console.log('Owned PostGIS and new IdP fixtures started');
} else if (mode === 'apps' || mode === 'server' || mode === 'admin') {
  const native = join(previous, 'payload/tastegeo-server.exe');
  assert.equal(sha(native), 'e23525f234b5283f093296960e3318fbee234a10a4fac488726d9c5a532b0d0c');
  if (mode !== 'admin') {
  const ws = join(root, 'catalog/workspaces/qa');
  mkdirSync(join(ws, 'postgis/features'), { recursive: true });
  for (const [path, xml] of Object.entries({
    'workspace.xml': '<workspace><name>qa</name></workspace>',
    'namespace.xml': '<namespace><prefix>qa</prefix><uri>urn:qa:session-recovery</uri></namespace>',
    'postgis/datastore.xml': '<dataStore><name>postgis</name><type>PostGIS</type><connectionParameters><entry key="secretReference">POSTGIS_URL</entry><entry key="schema">qa_edit</entry></connectionParameters></dataStore>',
    'postgis/features/featuretype.xml': '<featureType><name>features</name><nativeName>features</nativeName><srs>EPSG:4326</srs></featureType>',
    'postgis/features/layer.xml': '<layer><name>features</name><type>VECTOR</type><resource class="featureType"><name>features</name></resource><enabled>true</enabled></layer>',
  })) writeFileSync(join(ws, path), xml);
  mkdirSync(join(root, 'state'), { recursive: true });
  launch('server', native, [], root, { GEOSERVER_DATA_DIR: join(root, 'catalog'), GEOSERVER_RS_LISTEN_ADDRESS: '127.0.0.1:6861', GEOSERVER_RS_STATE_PATH: join(root, 'state/native.json'),
    GEOSERVER_RS_BEARER_TOKEN: 'isolated-draft-reader-only-0123456789', GEOSERVER_RS_ADMIN_BEARER_TOKEN: 'isolated-draft-admin-only-0123456789', POSTGIS_URL: 'postgresql://geo_draft@127.0.0.1:5561/geo_draft?sslmode=disable', GEOSERVER_RS_LOCK_SCHEMA: 'edit_locks', GEOSERVER_RS_LOCK_PREFIX: 'qa' });
  }
  if (mode !== 'server') {
  const app = join(repo, 'apps/admin');
  const dist = process.argv[3] || '.runtime/edit-session-20261015';
  const build = join(app, dist);
  const standalone = join(build, 'standalone');
  cpSync(join(build, 'static'), join(standalone, dist, 'static'), { recursive: true });
  cpSync(join(app, 'public'), join(standalone, 'public'), { recursive: true });
  cpSync(join(standalone, 'server.js'), join(standalone, 'server.cjs'));
  const salt = Buffer.from('isolated-draft-salt');
  const hash = ['pbkdf2-sha256', '100000', salt.toString('base64url'), pbkdf2Sync('isolated-local-admin-only-0123456789', salt, 100000, 32, 'sha256').toString('base64url')].join(':');
  launch('admin', process.execPath, [join(standalone, 'server.cjs')], standalone, { NODE_ENV: 'production', PORT: '3261', HOSTNAME: 'localhost', NEXT_TELEMETRY_DISABLED: '1', NEXT_PUBLIC_SITE_URL: 'http://localhost:3261', TASTEGEO_ADMIN_ALERTS: 'off', TASTEGEO_ANNOUNCEMENTS: '0',
    TASTEGEO_ADMIN_USERNAME: 'isolated-local', TASTEGEO_ADMIN_PASSWORD_HASH: hash, TASTEGEO_ADMIN_SESSION_SECRET: 'isolated-draft-session-only-0123456789-abcdefghij', TASTEGEO_ADMIN_SESSION_TTL_SECONDS: '300',
    TASTEGEO_ADMIN_CREDENTIALS_FILE: join(root, 'state/credentials'), TASTEGEO_ADMIN_SERVERS_FILE: join(root, 'state/servers.json'), TASTEGEO_AUDIT_FILE: join(root, 'state/audit.jsonl'),
    TASTEGEO_BASE_URL: 'http://127.0.0.1:6861', TASTEGEO_SERVER_KIND: 'tastegeo', TASTEGEO_AUTH_MODE: 'bearer', TASTEGEO_BEARER_TOKEN: 'isolated-draft-admin-only-0123456789',
    TASTEGEO_OIDC_ISSUER: 'http://127.0.0.1:8561/realms/tastegeo-draft', TASTEGEO_OIDC_CLIENT_ID: 'tastegeo-admin', TASTEGEO_OIDC_REDIRECT_URL: 'http://localhost:3261/api/auth/oidc/callback', TASTEGEO_OIDC_ROLE_CLAIM: 'realm_access.roles', TASTEGEO_OIDC_ADMIN_VALUES: 'gis-admin', TASTEGEO_OIDC_EDITOR_VALUES: 'gis-editor', TASTEGEO_OIDC_VIEWER_VALUES: 'gis-viewer', TASTEGEO_OIDC_DEFAULT_ROLE: 'none' });
  writeFileSync(join(root, mode === 'admin' ? 'final-artifacts.json' : 'artifact-reuse.json'), JSON.stringify({ native: { path: native, sha256: sha(native), baselineVersion: '0.2.4', unchangedRuntimeReused: true }, admin: { path: join(standalone, 'server.js'), sha256: sha(join(standalone, 'server.js')), version: '0.2.5' } }, null, 2));
  console.log('Owned Server and current production Admin started');
  }
} else throw Error('Expected fixtures or apps');
