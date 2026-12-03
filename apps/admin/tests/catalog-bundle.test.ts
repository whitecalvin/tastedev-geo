import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { exportBundle, type RestReader } from '@/lib/catalog-bundle/export';
import { bundleWorkspaces, dataStoreFromRest, layerGroupFromRest, parseBundle, retargetWorkspace } from '@/lib/catalog-bundle/model';
import { gridSetGeoServerXml } from '@/lib/catalog-bundle/extras';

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
  '/rest/services/wms/settings.json': { wms: { enabled: true, name: 'WMS', title: '지도', abstrct: '요약' } },
  '/rest/services/wfs/settings.json': { wfs: { enabled: true, title: '피처', serviceLevel: 'COMPLETE', maxFeatures: 1000 } },
  '/rest/services/wmts/settings.json': { wmts: { enabled: false } },
  '/rest/services/wcs/settings.json': { wcs: { enabled: true } },
  '/rest/security/acl/layers.json': { 'topp.roads.r': 'ROLE_A', 'sf.x.r': '*', '*.*.r': '*' },
};
const CITY = { name: 'city', epsg: 5186, originX: 0, originY: 0, tilesWide: 1, tilesHigh: 1, resolution: 1024, maxLevel: 2 };
// GWC 는 XML 로 — 격자 목록 · 격자 · 레이어 캐시 설정.
const GWC: Record<string, string> = {
  '/gwc/rest/gridsets': '<gridSets><gridSet><name>EPSG:4326</name></gridSet><gridSet><name>city</name></gridSet><gridSet><name>UTM52WGS84Quad</name></gridSet><gridSet><name>WebMercatorQuadx2</name></gridSet></gridSets>',
  '/gwc/rest/gridsets/city.xml': gridSetGeoServerXml(CITY),
  '/gwc/rest/gridsets/UTM52WGS84Quad.xml': gridSetGeoServerXml({ ...CITY, name: 'UTM52WGS84Quad', epsg: 32652 }),
  '/gwc/rest/layers/topp:roads.xml': '<GeoServerLayer><name>topp:roads</name><gridSubsets><gridSubset><gridSetName>UTM52WGS84Quad</gridSetName></gridSubset></gridSubsets><expireCache>60</expireCache></GeoServerLayer>',
};
const SLD = (name: string) => `<StyledLayerDescriptor><NamedLayer><Name>${name}</Name></NamedLayer></StyledLayerDescriptor>`;
const reader = (documents: Record<string, unknown>, calls: string[] = []): RestReader => ({
  json: async (path) => { calls.push(path); if (!(path in documents)) throw new Error(`404 ${path}`); return documents[path]; },
  text: async (path) => {
    calls.push(path);
    if (path.startsWith('/gwc/')) { if (path in GWC) return GWC[path]; throw new Error(`404 ${path}`); }
    return SLD(path.split('/').pop()!.replace('.sld', ''));
  },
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
    assert.deepEqual(bundle.services.map((one) => [one.service, one.enabled, one.abstract]), [['wms', true, '요약'], ['wfs', true, null], ['wmts', false, null], ['wcs', true, null]]);
    assert.equal(bundle.services[1].maxFeatures, 1000);
    assert.deepEqual(bundle.gridSets.map((one) => one.name).sort(), ['UTM52WGS84Quad', 'city'], 'custom gridsets and the stock ones a layer uses');
    assert.deepEqual(bundle.tileLayers, [{ layer: 'topp:roads', expireSeconds: 60, quotaBytes: null }]);
    assert.deepEqual(bundle.dataRules.map((one) => one.rule), ['*.*.r', 'sf.x.r', 'topp.roads.r']);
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
    assert.deepEqual(bundle.dataRules, [{ rule: 'topp.roads.r', roles: ['ROLE_A'] }], 'only the rules of the exported layer');
    assert.deepEqual(bundle.services, [], 'service settings come with a whole server only');
    const moved = retargetWorkspace(bundle, 'topp', 'city');
    assert.deepEqual(moved.tileLayers.map((one) => one.layer), ['city:roads']);
    assert.deepEqual(moved.dataRules.map((one) => one.rule), ['city.roads.r']);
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
