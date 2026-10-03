import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, describe, it, mock } from 'node:test';
import {
  buildServerUrl,
  connectionInputSchema,
  defaultConnection,
  healthPaths,
  normalizeBaseUrl,
  openSecret,
  sealSecret,
  serverStore,
  ServerStoreError,
} from '@/lib/servers/connections';
import { probeConnection } from '@/lib/servers/probe';

const directory = mkdtempSync(join(tmpdir(), 'tastegeo-servers-'));
after(() => rmSync(directory, { recursive: true, force: true }));
const secret = 'test-session-secret-that-is-at-least-32-characters';
const environment = { TASTEGEO_BASE_URL: 'http://127.0.0.1:8081/', TASTEGEO_AUTH_MODE: 'bearer', TASTEGEO_BEARER_TOKEN: 'local-token' } as unknown as NodeJS.ProcessEnv;

describe('server connection addresses', () => {
  it('keeps a path prefix such as /geoserver and never leaves it', () => {
    const geoserver = { baseUrl: normalizeBaseUrl('http://gis.example:8080/geoserver/') };
    assert.equal(geoserver.baseUrl, 'http://gis.example:8080/geoserver');
    assert.equal(buildServerUrl(geoserver, '/rest/workspaces.json').href, 'http://gis.example:8080/geoserver/rest/workspaces.json');
    assert.equal(buildServerUrl(geoserver, '/wms', new URLSearchParams({ SERVICE: 'WMS' })).href, 'http://gis.example:8080/geoserver/wms?SERVICE=WMS');
    assert.equal(buildServerUrl({ baseUrl: 'http://127.0.0.1:8081' }, '/health/ready').href, 'http://127.0.0.1:8081/health/ready');
    for (const bad of ['rest', '//evil.example/x', '/../web', '/rest/../../x', '/rest/./x', '/a\\b']) {
      assert.throws(() => buildServerUrl(geoserver, bad), bad);
    }
  });

  it('accepts only clean http(s) addresses in the form', () => {
    const base = { name: 'x', kind: 'geoserver', authMode: 'none' };
    assert.equal(connectionInputSchema.safeParse({ ...base, baseUrl: 'http://host:8080/geoserver' }).success, true);
    for (const baseUrl of ['ftp://host', 'http://user:pw@host', 'http://host/geoserver?x=1', 'not a url']) {
      assert.equal(connectionInputSchema.safeParse({ ...base, baseUrl }).success, false, baseUrl);
    }
  });

  it('checks health on the paths each kind has', () => {
    assert.deepEqual(healthPaths('tastegeo'), { live: '/health/live', ready: '/health/ready' });
    assert.deepEqual(healthPaths('geoserver'), { live: '/rest/about/version.json', ready: '/rest/about/version.json' });
  });
});

describe('server connection store', () => {
  it('lists the admin.env server first and cannot remove it', () => {
    const store = serverStore({ path: join(directory, 'a.json'), sessionSecret: secret, environment });
    const [first] = store.list();
    assert.equal(first.id, 'default');
    assert.equal(first.builtin, true);
    assert.equal(first.baseUrl, 'http://127.0.0.1:8081');
    assert.equal(first.secret, 'local-token');
    assert.equal(defaultConnection(environment).kind, 'tastegeo');
    assert.throws(() => store.remove('default'), ServerStoreError);
  });

  it('overrides the built-in server from the screen and resets it to admin.env', () => {
    const path = join(directory, 'state', 'override.json');
    const store = serverStore({ path, sessionSecret: secret, environment });
    const other = store.add(connectionInputSchema.parse({ name: 'GIS', kind: 'geoserver', baseUrl: 'http://gis:8080/geoserver', authMode: 'none' }));

    // 비밀 값을 비워 두면(같은 인증) admin.env 의 토큰을 그대로 봉인해 둔다.
    const renamed = store.update('default', connectionInputSchema.parse({ name: '로컬', kind: 'tastegeo', baseUrl: 'http://127.0.0.1:9090', authMode: 'bearer', secret: '' }));
    assert.equal(renamed.id, 'default');
    assert.equal(renamed.builtin, true);
    assert.equal(renamed.overridden, true);
    assert.equal(renamed.baseUrl, 'http://127.0.0.1:9090');
    assert.equal(store.get('default')?.secret, 'local-token');
    assert.doesNotMatch(readFileSync(path, 'utf8'), /local-token/);

    const basic = store.update('default', connectionInputSchema.parse({ name: '로컬', kind: 'geoserver', baseUrl: 'http://127.0.0.1:8080/geoserver', authMode: 'basic', username: 'admin', secret: 'geoserver' }));
    assert.equal(basic.username, 'admin');
    assert.equal(store.get('default')?.secret, 'geoserver');
    assert.throws(() => store.update('default', connectionInputSchema.parse({ name: 'GIS', kind: 'tastegeo', baseUrl: 'http://h:1', authMode: 'none' })), /같은 이름/);

    // 다른 연결을 더하고 지워도 덮어쓴 값은 남는다.
    store.remove(other.id);
    assert.equal(store.get('default')?.name, '로컬');

    const reset = store.resetDefault();
    assert.equal(reset.overridden, undefined);
    assert.equal(reset.baseUrl, 'http://127.0.0.1:8081');
    assert.equal(store.get('default')?.secret, 'local-token');
  });

  it('adds, updates (keeping a blank secret) and removes connections, encrypting secrets at rest', () => {
    const path = join(directory, 'state', 'servers.json');
    const store = serverStore({ path, sessionSecret: secret, environment });
    const added = store.add(connectionInputSchema.parse({ name: '운영 GeoServer', kind: 'geoserver', baseUrl: 'http://gis:8080/geoserver/', authMode: 'basic', username: 'admin', secret: 'geoserver-pass' }));
    assert.equal(added.baseUrl, 'http://gis:8080/geoserver');
    const raw = readFileSync(path, 'utf8');
    assert.doesNotMatch(raw, /geoserver-pass/);
    assert.equal(store.get(added.id)?.secret, 'geoserver-pass');
    assert.equal(store.list().length, 2);

    const renamed = store.update(added.id, connectionInputSchema.parse({ name: '운영', kind: 'geoserver', baseUrl: 'http://gis:8080/geoserver', authMode: 'basic', username: 'admin', secret: '' }));
    assert.equal(renamed.name, '운영');
    assert.equal(renamed.secret, 'geoserver-pass');

    // 이름은 겹칠 수 없고(기본 서버 이름 포함), 주소는 겹쳐도 된다.
    assert.throws(() => store.add(connectionInputSchema.parse({ name: '운영', kind: 'geoserver', baseUrl: 'http://other:8080/geoserver', authMode: 'none' })), /같은 이름/);
    assert.throws(() => store.add(connectionInputSchema.parse({ name: store.list()[0].name.toUpperCase(), kind: 'tastegeo', baseUrl: 'http://h:1', authMode: 'none' })), /같은 이름/);
    const sameAddress = store.add(connectionInputSchema.parse({ name: '운영 읽기 전용', kind: 'geoserver', baseUrl: 'http://gis:8080/geoserver', authMode: 'none' }));
    store.remove(sameAddress.id);

    store.remove(added.id);
    assert.equal(store.list().length, 1);
  });

  it('copies a connection with its secret and a fresh unique name, including the built-in one', () => {
    const path = join(directory, 'state', 'copies.json');
    const store = serverStore({ path, sessionSecret: secret, environment });
    const added = store.add(connectionInputSchema.parse({ name: 'GIS', kind: 'geoserver', baseUrl: 'http://gis:8080/geoserver', authMode: 'basic', username: 'admin', secret: 'pass' }));
    const first = store.copy(added.id);
    const second = store.copy(added.id);
    assert.equal(first.name, 'GIS 사본');
    assert.equal(second.name, 'GIS 사본 2');
    assert.notEqual(first.id, added.id);
    assert.equal(first.baseUrl, added.baseUrl);
    assert.equal(first.username, 'admin');
    assert.equal(store.get(first.id)?.secret, 'pass');
    assert.doesNotMatch(readFileSync(path, 'utf8'), /"pass"/);

    const builtinCopy = store.copy('default');
    assert.equal(builtinCopy.builtin, false);
    assert.equal(builtinCopy.baseUrl, 'http://127.0.0.1:8081');
    assert.equal(store.get(builtinCopy.id)?.secret, 'local-token');
    assert.throws(() => store.copy('missing'), ServerStoreError);
  });

  it('refuses to add when no file is configured', () => {
    const store = serverStore({ path: undefined, sessionSecret: secret, environment });
    assert.equal(store.editable, false);
    assert.throws(() => store.add(connectionInputSchema.parse({ name: 'x', kind: 'tastegeo', baseUrl: 'http://h:1', authMode: 'none' })), ServerStoreError);
  });

  it('cannot open a secret sealed with another session secret', () => {
    const sealed = sealSecret('token-value', secret);
    assert.equal(openSecret(sealed, secret), 'token-value');
    assert.equal(openSecret(sealed, 'another-session-secret-of-32-characters!!'), '');
  });
});

describe('connection test', () => {
  it('reports a reachable GeoServer with its version, and an authentication refusal clearly', async () => {
    const asked: string[] = [];
    mock.method(globalThis, 'fetch', async (url: URL) => {
      asked.push(String(url));
      return new Response(JSON.stringify({ about: { resource: [{ '@name': 'GeoServer', Version: '2.27.1' }] } }), { status: 200 });
    });
    const connection = { id: 'x', name: 'G', kind: 'geoserver' as const, baseUrl: 'http://gis:8080/geoserver', authMode: 'basic' as const, username: 'admin', secret: 'pw', timeoutMs: 1000, builtin: false };
    const ok = await probeConnection(connection);
    assert.equal(ok.ok, true);
    assert.equal(ok.version, '2.27.1');
    assert.ok(asked.every((url) => url.startsWith('http://gis:8080/geoserver/rest/about/version.json')));
    mock.restoreAll();

    mock.method(globalThis, 'fetch', async () => new Response('denied', { status: 401 }));
    const refused = await probeConnection(connection);
    assert.equal(refused.ok, false);
    assert.match(refused.message, /인증이 거부/);
    mock.restoreAll();
  });
});
