import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { applyImport, planImport, storeKeyOf, type ImportOptions, type RestTarget } from '@/lib/catalog-bundle/import';
import { emptyBundle, type CatalogBundle } from '@/lib/catalog-bundle/model';

type Sent = { method: string; path: string; body: string; contentType: string };
const target = (existing: string[] = [], fail: string[] = []) => {
  const sent: Sent[] = [];
  const rest: RestTarget = {
    exists: async (path) => existing.includes(path),
    send: async (method, path, body, contentType) => {
      sent.push({ method, path, body, contentType });
      return fail.includes(path) ? { ok: false, status: 400, message: 'bad' } : { ok: true, status: 201, message: '' };
    },
  };
  return { rest, sent };
};

// GeoServer 에서 내보낸 꼴 — PostGIS 저장소 하나, 피처 타입 · 레이어 · 그룹 · 스타일.
function geoserverBundle(): CatalogBundle {
  return {
    ...emptyBundle({ name: 'gs', kind: 'geoserver' }, { kind: 'workspace', workspace: 'topp' }, '2026-10-05T00:00:00Z'),
    workspaces: [{ name: 'topp', uri: 'http://topp.example' }],
    styles: [{ workspace: 'topp', name: 'roads_line', sld: '<StyledLayerDescriptor/>' }],
    dataStores: [{ workspace: 'topp', name: 'pg', kind: 'postgis', type: 'PostGIS', params: { host: 'db.local', port: '5432', database: 'gis', schema: 'public', user: 'geo' } }],
    featureTypes: [{ workspace: 'topp', store: 'pg', name: 'roads', nativeName: 'roads_table', srs: 'EPSG:5186', title: '도로', abstract: null, keywords: ['roads'] }],
    layers: [{ workspace: 'topp', name: 'roads', defaultStyle: 'topp:roads_line', styles: [], queryable: true }],
    layerGroups: [{ workspace: 'topp', name: 'base', title: '기본', members: [{ layer: 'topp:roads', style: null }] }],
  };
}
const skip = (stores: ImportOptions['stores'] = {}): ImportOptions => ({ conflict: 'skip', stores });
const actions = (plan: Array<{ category: string; key: string; action: string }>) => plan.map((one) => `${one.category} ${one.key} ${one.action}`);

describe('catalog bundle import', () => {
  it('blocks a GeoServer PostGIS store on TASTEGEO until a secret reference is given', async () => {
    const { rest } = target();
    const plan = await planImport(geoserverBundle(), 'tastegeo', skip(), rest);
    const store = plan.find((one) => one.category === 'datastore');
    assert.equal(store?.action, 'blocked');
    assert.deepEqual(store?.needs, ['secretReference']);
    assert.equal(plan.find((one) => one.category === 'featuretype')?.action, 'blocked');
    assert.equal(plan.find((one) => one.category === 'layer')?.action, 'blocked');

    const bad = await planImport(geoserverBundle(), 'tastegeo', skip({ [storeKeyOf('datastore', 'topp', 'pg')]: { secretReference: 'lower-case' } }), rest);
    assert.equal(bad.find((one) => one.category === 'datastore')?.action, 'blocked', 'only environment variable names');
  });

  it('writes a GeoServer bundle into TASTEGEO in dependency order', async () => {
    const { rest, sent } = target();
    const options = skip({ [storeKeyOf('datastore', 'topp', 'pg')]: { secretReference: 'TOPP_PG' } });
    const bundle = geoserverBundle();
    const plan = await planImport(bundle, 'tastegeo', options, rest);
    assert.deepEqual(actions(plan), [
      'workspace topp create', 'style topp:roads_line create', 'datastore topp:pg create', 'featuretype topp:roads create', 'layer topp:roads update', 'layergroup topp:base create',
    ]);
    const results = await applyImport(bundle, 'tastegeo', options, plan, rest);
    assert.ok(results.every((one) => one.ok));
    assert.deepEqual(sent.map((one) => `${one.method} ${one.path}`), [
      'POST /rest/workspaces.json',
      'PUT /rest/namespaces/topp.json',
      'POST /rest/workspaces/topp/styles?name=roads_line',
      'POST /rest/workspaces/topp/datastores.json',
      'POST /rest/workspaces/topp/datastores/pg/featuretypes.json',
      'PUT /rest/workspaces/topp/layers/roads.json',
      'POST /rest/workspaces/topp/layergroups.json',
    ]);
    assert.equal(sent[2].contentType, 'application/vnd.ogc.sld+xml');
    assert.deepEqual(JSON.parse(sent[3].body), { dataStore: { name: 'pg', type: 'PostGIS', connectionParameters: { secretReference: { string: 'TOPP_PG' }, schema: { string: 'public' } } } });
    assert.deepEqual(JSON.parse(sent[5].body), { layer: { defaultStyle: 'topp:roads_line', queryable: true } });
    const group = JSON.parse(sent[6].body).layerGroup;
    assert.ok(Array.isArray(group.publishables.published) && Array.isArray(group.styles.style), 'TASTEGEO groups take arrays');
    assert.equal(group.title, '기본');
  });

  it('writes a TASTEGEO bundle into GeoServer with connection entries', async () => {
    const bundle: CatalogBundle = { ...geoserverBundle(), source: { name: 'tg', kind: 'tastegeo' } };
    bundle.dataStores = [{ workspace: 'topp', name: 'pg', kind: 'postgis', type: 'PostGIS', params: { schema: 'public' } }];
    const { rest, sent } = target(['/rest/workspaces/topp.json']);
    const first = await planImport(bundle, 'geoserver', skip(), rest);
    assert.deepEqual(first.find((one) => one.category === 'datastore')?.needs, ['host', 'database', 'user', 'password']);
    const options = skip({ [storeKeyOf('datastore', 'topp', 'pg')]: { host: 'db', database: 'gis', user: 'geo', password: 'pw' } });
    const plan = await planImport(bundle, 'geoserver', options, rest);
    assert.equal(plan[0].action, 'skip', 'workspace already there');
    await applyImport(bundle, 'geoserver', options, plan, rest);
    const store = JSON.parse(sent.find((one) => one.path.endsWith('/datastores.json'))!.body).dataStore;
    assert.deepEqual(store.connectionParameters.entry, [
      { '@key': 'dbtype', $: 'postgis' }, { '@key': 'host', $: 'db' }, { '@key': 'port', $: '5432' }, { '@key': 'database', $: 'gis' },
      { '@key': 'schema', $: 'public' }, { '@key': 'user', $: 'geo' }, { '@key': 'passwd', $: 'pw' },
    ]);
    const layer = JSON.parse(sent.find((one) => one.path.endsWith('/layers/roads.json'))!.body);
    assert.deepEqual(layer, { layer: { defaultStyle: { name: 'topp:roads_line' }, queryable: true } });
    assert.ok(!sent.some((one) => one.path === '/rest/workspaces.json'));
  });

  it('skips or overwrites what already exists', async () => {
    const existing = ['/rest/workspaces/topp.json', '/rest/workspaces/topp/styles/roads_line.json', '/rest/workspaces/topp/datastores/pg.json',
      '/rest/workspaces/topp/datastores/pg/featuretypes/roads.json', '/rest/workspaces/topp/layers/roads.json', '/rest/workspaces/topp/layergroups/base.json'];
    const { rest } = target(existing);
    const skipped = await planImport(geoserverBundle(), 'tastegeo', skip(), rest);
    assert.ok(skipped.every((one) => one.action === 'skip'));
    const overwrite = await planImport(geoserverBundle(), 'tastegeo', { conflict: 'overwrite', stores: { [storeKeyOf('datastore', 'topp', 'pg')]: { secretReference: 'TOPP_PG' } } }, rest);
    assert.deepEqual(actions(overwrite), [
      'workspace topp skip', 'style topp:roads_line update', 'datastore topp:pg update', 'featuretype topp:roads update', 'layer topp:roads update', 'layergroup topp:base update',
    ]);
    const { rest: writer, sent } = target(existing);
    await applyImport(geoserverBundle(), 'tastegeo', { conflict: 'overwrite', stores: { [storeKeyOf('datastore', 'topp', 'pg')]: { secretReference: 'TOPP_PG' } } }, overwrite, writer);
    assert.ok(sent.some((one) => one.method === 'PUT' && one.path === '/rest/workspaces/topp/styles/roads_line.sld'));
    assert.ok(sent.some((one) => one.method === 'PUT' && one.path === '/rest/workspaces/topp/layergroups/base.json'));
  });

  it('blocks TASTEGEO-incompatible groups and skips children of a failed store', async () => {
    const bundle = geoserverBundle();
    bundle.layerGroups = [
      { workspace: null, name: 'global', title: null, members: [{ layer: 'topp:roads', style: null }] },
      { workspace: 'topp', name: 'mixed', title: null, members: [{ layer: 'other:x', style: null }] },
    ];
    const options = skip({ [storeKeyOf('datastore', 'topp', 'pg')]: { secretReference: 'TOPP_PG' } });
    const { rest } = target([], ['/rest/workspaces/topp/datastores.json']);
    const plan = await planImport(bundle, 'tastegeo', options, rest);
    assert.deepEqual(plan.filter((one) => one.category === 'layergroup').map((one) => one.action), ['blocked', 'blocked']);
    const geoserver = await planImport(bundle, 'geoserver', skip({ [storeKeyOf('datastore', 'topp', 'pg')]: { host: 'h', database: 'd', user: 'u', password: 'p' } }), target().rest);
    assert.deepEqual(geoserver.filter((one) => one.category === 'layergroup').map((one) => one.action), ['create', 'create'], 'GeoServer takes both');

    const results = await applyImport(bundle, 'tastegeo', options, plan, rest);
    assert.equal(results.find((one) => one.category === 'datastore')?.ok, false);
    const type = results.find((one) => one.category === 'featuretype');
    assert.equal(type?.ok, false);
    assert.ok(!results.some((one) => one.category === 'layer'), 'no layer write after its store failed');
  });
});
