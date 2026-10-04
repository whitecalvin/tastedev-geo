import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { exportBundle, type RestReader } from '@/lib/catalog-bundle/export';
import { bundleWorkspaces, dataStoreFromRest, layerGroupFromRest, parseBundle, retargetWorkspace } from '@/lib/catalog-bundle/model';

// GeoServer 꼴 REST — 하나뿐인 목록은 객체, 연결 정보는 entry, 레이어는 resource href 를 준다.
const GEOSERVER: Record<string, unknown> = {
  '/rest/workspaces.json': { workspaces: { workspace: { name: 'topp' } } },
  '/rest/namespaces/topp.json': { namespace: { prefix: 'topp', uri: 'http://topp.example' } },
  '/rest/workspaces/topp/styles.json': { styles: { style: { name: 'roads_line' } } },
  '/rest/workspaces/topp/datastores.json': { dataStores: { dataStore: { name: 'pg' } } },
  '/rest/workspaces/topp/datastores/pg.json': { dataStore: { name: 'pg', type: 'PostGIS', connectionParameters: { entry: [{ '@key': 'host', $: 'db.local' }, { '@key': 'port', $: '5432' }, { '@key': 'database', $: 'gis' }, { '@key': 'user', $: 'geo' }, { '@key': 'passwd', $: 'crypt1:xyz' }, { '@key': 'schema', $: 'public' }] } } },
  '/rest/workspaces/topp/datastores/pg/featuretypes.json': { featureTypes: { featureType: { name: 'roads' } } },
  '/rest/workspaces/topp/datastores/pg/featuretypes/roads.json': { featureType: { name: 'roads', nativeName: 'roads_table', srs: 'EPSG:5186', title: '도로', keywords: { string: 'roads' }, store: { '@class': 'dataStore', name: 'topp:pg' } } },
  '/rest/workspaces/topp/coveragestores.json': { coverageStores: '' },
  '/rest/workspaces/topp/layers.json': { layers: { layer: { name: 'roads' } } },
  '/rest/workspaces/topp/layers/roads.json': { layer: { name: 'roads', defaultStyle: { name: 'topp:roads_line' }, styles: { style: { name: 'line' } }, queryable: true, resource: { '@class': 'featureType', name: 'topp:roads', href: 'http://x/geoserver/rest/workspaces/topp/datastores/pg/featuretypes/roads.json' } } },
  '/rest/workspaces/topp/layergroups.json': { layerGroups: { layerGroup: { name: 'base' } } },
  '/rest/workspaces/topp/layergroups/base.json': { layerGroup: { name: 'base', title: '기본', workspace: { name: 'topp' }, publishables: { published: { '@type': 'layer', name: 'topp:roads' } }, styles: { style: '' } } },
  '/rest/styles.json': { styles: { style: [{ name: 'line' }, { name: 'point' }] } },
  '/rest/layergroups.json': { layerGroups: '' },
};
const SLD = (name: string) => `<StyledLayerDescriptor><NamedLayer><Name>${name}</Name></NamedLayer></StyledLayerDescriptor>`;
const reader = (documents: Record<string, unknown>, calls: string[] = []): RestReader => ({
  json: async (path) => { calls.push(path); if (!(path in documents)) throw new Error(`404 ${path}`); return documents[path]; },
  text: async (path) => { calls.push(path); return SLD(path.split('/').pop()!.replace('.sld', '')); },
});

describe('catalog bundle', () => {
  it('reads GeoServer and TASTEGEO store documents without secrets', () => {
    const geoserver = dataStoreFromRest('topp', GEOSERVER['/rest/workspaces/topp/datastores/pg.json']);
    assert.deepEqual(geoserver, { workspace: 'topp', name: 'pg', kind: 'postgis', type: 'PostGIS', params: { host: 'db.local', port: '5432', database: 'gis', schema: 'public', user: 'geo' } });
    const tastegeo = dataStoreFromRest('demo', { dataStore: { name: 'files', type: 'File', connectionParameters: { url: { string: 'file:data/roads.gpkg' } } } });
    assert.equal(tastegeo?.kind, 'geopackage');
    assert.equal(tastegeo?.params.url, 'file:data/roads.gpkg');
    const group = layerGroupFromRest('demo', { layerGroup: { name: 'g', publishables: { published: [{ name: 'roads' }] }, styles: { style: [null] } } });
    assert.deepEqual(group?.members, [{ layer: 'demo:roads', style: null }]);
  });

  it('exports a whole GeoServer with styles, stores, types, layers and groups', async () => {
    const bundle = await exportBundle(reader(GEOSERVER), { name: 'gs', kind: 'geoserver' }, { kind: 'server' });
    assert.deepEqual(bundle.workspaces, [{ name: 'topp', uri: 'http://topp.example' }]);
    assert.deepEqual(bundle.styles.map((one) => `${one.workspace ?? '-'}:${one.name}`).sort(), ['-:line', '-:point', 'topp:roads_line']);
    assert.equal(bundle.dataStores.length, 1);
    assert.equal(bundle.featureTypes[0].nativeName, 'roads_table');
    assert.deepEqual(bundle.featureTypes[0].keywords, ['roads']);
    assert.deepEqual(bundle.layers, [{ workspace: 'topp', name: 'roads', defaultStyle: 'topp:roads_line', styles: ['line'], queryable: true }]);
    assert.deepEqual(bundle.layerGroups, [{ workspace: 'topp', name: 'base', title: '기본', members: [{ layer: 'topp:roads', style: null }] }]);
    assert.deepEqual(bundle.warnings, []);
    assert.equal(JSON.stringify(bundle).includes('crypt1'), false, 'no password leaves the server');
  });

  it('exports one layer with its resource, store and styles, and retargets it to another workspace', async () => {
    const calls: string[] = [];
    const bundle = await exportBundle(reader(GEOSERVER, calls), { name: 'gs', kind: 'geoserver' }, { kind: 'layer', workspace: 'topp', name: 'roads' });
    assert.equal(bundle.dataStores.length, 1);
    assert.equal(bundle.featureTypes.length, 1);
    assert.equal(bundle.layers.length, 1);
    assert.deepEqual(bundle.styles.map((one) => one.name).sort(), ['line', 'roads_line']);
    assert.ok(!calls.includes('/rest/workspaces/topp/datastores.json'), 'the layer href points at its resource');
    assert.deepEqual(bundleWorkspaces(bundle), ['topp']);
    const moved = retargetWorkspace(bundle, 'topp', 'city');
    assert.deepEqual(bundleWorkspaces(moved), ['city']);
    assert.equal(moved.layers[0].defaultStyle, 'city:roads_line');
    assert.deepEqual(moved.layers[0].styles, ['line'], 'global styles stay global');
    assert.equal(moved.styles.find((one) => one.name === 'line')?.workspace, null);
  });

  it('keeps going when a read fails and checks bundle files', async () => {
    const broken = { ...GEOSERVER };
    delete broken['/rest/workspaces/topp/datastores/pg/featuretypes/roads.json'];
    const bundle = await exportBundle(reader(broken), { name: 'gs', kind: 'geoserver' }, { kind: 'workspace', workspace: 'topp' });
    assert.equal(bundle.featureTypes.length, 0);
    assert.equal(bundle.warnings.length, 1);
    assert.deepEqual(parseBundle(JSON.parse(JSON.stringify(bundle)))?.root, { kind: 'workspace', workspace: 'topp' });
    assert.equal(parseBundle({ format: 'other' }), null);
  });
});
