import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { backupFileName, connectionsToRestore, makeBundle, parseBundle, summarizeState } from '@/lib/tastegeo/backup';
import type { ServerConnectionView } from '@/lib/servers/kinds';

const view = (name: string, extra: Partial<ServerConnectionView> = {}): ServerConnectionView => ({
  id: name, name, kind: 'geoserver', baseUrl: `http://${name}/geoserver`, authMode: 'basic', username: 'admin', timeoutMs: 10_000, builtin: false, hasSecret: true, ...extra,
} as ServerConnectionView);

const state = { schema_version: 1, catalog: { workspaces: { demo: {} }, stores: { 'demo:pg': {} }, resources: {}, styles: { line: {} }, layers: { 'demo:roads': {}, 'demo:rivers': {} }, layer_groups: {} } };

describe('backup', () => {
  it('bundles the catalog and connections without secrets or the built-in connection', () => {
    const bundle = makeBundle({
      state, source: { name: '이 PC 의 TASTEGEO', kind: 'tastegeo', baseUrl: 'http://127.0.0.1:8081' },
      connections: [view('default', { builtin: true }), view('prod')], now: new Date('2026-10-04T05:06:07Z'),
    });
    assert.equal(bundle.connections.length, 1);
    assert.deepEqual(bundle.connections[0], { name: 'prod', kind: 'geoserver', baseUrl: 'http://prod/geoserver', authMode: 'basic', username: 'admin', timeoutMs: 10_000, hadSecret: true });
    assert.ok(!JSON.stringify(bundle).includes('secret"'));
    assert.equal(backupFileName(bundle), 'tastegeo-backup-PC-TASTEGEO-20261004050607.json');
  });

  it('reads its own bundle and a bare server state document, and rejects others', () => {
    const bundle = makeBundle({ state, source: null, connections: [view('prod')] });
    const back = parseBundle(JSON.stringify(bundle));
    assert.ok('bundle' in back);
    assert.equal(back.bundle.connections[0].name, 'prod');
    const bare = parseBundle(JSON.stringify(state));
    assert.ok('bundle' in bare && bare.bundle.state && bare.bundle.connections.length === 0);
    assert.ok('error' in parseBundle('{"kind":"other"}'));
    assert.ok('error' in parseBundle('not json'));
    assert.ok('error' in parseBundle(JSON.stringify({ ...bundle, version: 9 })));
  });

  it('keeps the request limits with the catalog', () => {
    const back = parseBundle(JSON.stringify(makeBundle({ state, controlFlow: 'ows.global=10\n', source: null, connections: null })));
    assert.ok('bundle' in back);
    assert.equal(back.bundle.controlFlow, 'ows.global=10\n');
    const old = parseBundle(JSON.stringify({ ...makeBundle({ state, source: null, connections: null }), controlFlow: undefined }));
    assert.ok('bundle' in old && old.bundle.controlFlow === null, 'a backup without limits leaves those of the server alone');
  });

  it('counts the catalog and skips connections whose names exist', () => {
    assert.deepEqual(summarizeState(state), { workspaces: 1, stores: 1, resources: 0, styles: 1, layers: 2, layerGroups: 0 });
    assert.equal(summarizeState(null), null);
    const bundle = makeBundle({ state: null, source: null, connections: [view('prod'), view('Staging')] });
    const plan = connectionsToRestore(bundle.connections, [{ name: 'staging' }]);
    assert.deepEqual(plan.add.map((one) => one.name), ['prod']);
    assert.deepEqual(plan.skip.map((one) => one.name), ['Staging']);
  });
});
