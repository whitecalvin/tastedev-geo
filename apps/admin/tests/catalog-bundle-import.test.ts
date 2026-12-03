import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { describe, it } from 'node:test';
import { exportBundle } from '@/lib/catalog-bundle/export';
import { applyImport, charsetFor, planImport, storeKeyOf, type ImportOptions, type RestTarget } from '@/lib/catalog-bundle/import';
import { coverageFromRest, emptyBundle, featureTypeFromRest, parseBundle, type CatalogBundle } from '@/lib/catalog-bundle/model';
import { captureBefore, snapshotChanges, undoImport } from '@/lib/catalog-bundle/snapshot';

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

  it('carries the description, bounds and transparent color of a resource to TASTEGEO', async () => {
    const box = { minx: 1, maxx: 2, miny: 3, maxy: 4 };
    const common = { srs: 'EPSG:5186', title: '제목', abstract: '설명', keywords: { string: ['a', 'b'] }, nativeBoundingBox: { ...box, crs: { '@class': 'projected', $: 'EPSG:5186' } } };
    const bundle: CatalogBundle = {
      ...emptyBundle({ name: 'gs', kind: 'geoserver' }, { kind: 'workspace', workspace: 'topp' }, '2026-12-03T00:00:00Z'),
      // 자료가 없는 레이어의 범위(0 … -1)는 보내지 않는다.
      featureTypes: [featureTypeFromRest('topp', 'pg', { featureType: { name: 'roads', ...common, latLonBoundingBox: { minx: 0, maxx: -1, miny: 0, maxy: -1, crs: 'EPSG:4326' } } })!],
      coverages: [coverageFromRest('topp', 'ortho', { coverage: { name: 'ortho', ...common, parameters: { entry: [{ string: 'Filter', null: '' }, { string: ['OutputTransparentColor', ''] }, { string: ['InputTransparentColor', '#000000'] }] } } })!],
    };
    for (const kind of ['tastegeo', 'geoserver'] as const) {
      const { rest, sent } = target(['/rest/workspaces/topp/datastores/pg.json', '/rest/workspaces/topp/coveragestores/ortho.json']);
      await applyImport(bundle, kind, skip(), await planImport(bundle, kind, skip(), rest), rest);
      const [vector, raster] = sent.map((one) => JSON.parse(one.body)).map((one) => one.featureType ?? one.coverage);
      for (const one of [vector, raster]) {
        assert.deepEqual([one.title, one.abstract, one.keywords, one.latLonBoundingBox], ['제목', '설명', { string: ['a', 'b'] }, undefined]);
        // GeoServer 는 범위를 자료에서 계산한다.
        assert.deepEqual(one.nativeBoundingBox, kind === 'tastegeo' ? { ...box, crs: 'EPSG:5186' } : undefined);
      }
      assert.deepEqual(raster.parameters.entry.at(-1), { string: ['OutputTransparentColor', '#000000'] });
    }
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

  it('blocks mixed-workspace groups on TASTEGEO and skips children of a failed store', async () => {
    const bundle = geoserverBundle();
    bundle.layerGroups = [
      { workspace: null, name: 'global', title: null, members: [{ layer: 'topp:roads', style: null }] },
      { workspace: 'topp', name: 'mixed', title: null, members: [{ layer: 'other:x', style: null }] },
    ];
    const options = skip({ [storeKeyOf('datastore', 'topp', 'pg')]: { secretReference: 'TOPP_PG' } });
    const { rest } = target([], ['/rest/workspaces/topp/datastores.json']);
    const plan = await planImport(bundle, 'tastegeo', options, rest);
    assert.deepEqual(plan.filter((one) => one.category === 'layergroup').map((one) => one.action), ['create', 'blocked'], 'global groups are fine, mixed workspace groups are not');
    const geoserver = await planImport(bundle, 'geoserver', skip({ [storeKeyOf('datastore', 'topp', 'pg')]: { host: 'h', database: 'd', user: 'u', password: 'p' } }), target().rest);
    assert.deepEqual(geoserver.filter((one) => one.category === 'layergroup').map((one) => one.action), ['create', 'create'], 'GeoServer takes both');

    const results = await applyImport(bundle, 'tastegeo', options, plan, rest);
    assert.equal(results.find((one) => one.category === 'datastore')?.ok, false);
    const type = results.find((one) => one.category === 'featuretype');
    assert.equal(type?.ok, false);
    assert.ok(!results.some((one) => one.category === 'layer'), 'no layer write after its store failed');
  });
});

// TASTEGEO 서버가 실제로 받는지 — 가져오기가 보낼 요청을 파일로 두고, 서버 시험(crates/tastegeo-server,
// import_bundle_replay_is_accepted_by_tastegeo_rest)이 그대로 다시 보낸다. 바꿀 때는 UPDATE_FIXTURES=1 로 다시 쓴다.
// GeoServer 가 /rest/styles/<이름>.sld 로 내주는 꼴(SLD 1.0, 이름공간 포함).
const geoserverSld = (name: string) => [
  '<?xml version="1.0" encoding="UTF-8"?>',
  '<StyledLayerDescriptor version="1.0.0" xsi:schemaLocation="http://www.opengis.net/sld StyledLayerDescriptor.xsd" xmlns="http://www.opengis.net/sld" xmlns:ogc="http://www.opengis.net/ogc" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">',
  `  <NamedLayer><Name>${name}</Name><UserStyle><Title>${name}</Title><FeatureTypeStyle><Rule>`,
  '    <LineSymbolizer><Stroke><CssParameter name="stroke">#0000FF</CssParameter><CssParameter name="stroke-width">2</CssParameter></Stroke></LineSymbolizer>',
  '  </Rule></FeatureTypeStyle></UserStyle></NamedLayer>',
  '</StyledLayerDescriptor>',
].join('\n');
describe('TASTEGEO replay fixture', () => {
  it('matches what the import writes', async () => {
    const bundle = geoserverBundle();
    bundle.styles.push({ workspace: null, name: 'line', sld: geoserverSld('line') });
    bundle.styles[0].sld = geoserverSld('roads_line');
    bundle.layers[0].styles = ['line'];
    // 전역 그룹 — 어느 워크스페이스의 레이어든 담는다.
    bundle.layerGroups.push({ workspace: null, name: 'everything', title: '전체', members: [{ layer: 'topp:roads', style: 'line' }] });
    // 서비스 설정 · 사용자 정의 타일 격자(카탈로그 밖).
    bundle.services = [{ service: 'wms', enabled: true, title: '도로 지도', abstract: '시험', serviceLevel: null, maxFeatures: null }];
    bundle.gridSets = [{ name: 'city-5186', epsg: 5186, originX: -30000, originY: -60000, tilesWide: 1, tilesHigh: 1, resolution: 2048, maxLevel: 12 }];
    // GeoServer 의 data_dir 상대 경로(file:data/…)는 TASTEGEO 의 data_dir 에서도 그대로 쓴다.
    bundle.dataStores.push({ workspace: 'topp', name: 'files', kind: 'shapefile', type: 'Shapefile', params: { url: 'file:data/files' } });
    const options = skip({ [storeKeyOf('datastore', 'topp', 'pg')]: { secretReference: 'TOPP_PG' } });
    const { rest, sent } = target();
    await applyImport(bundle, 'tastegeo', options, await planImport(bundle, 'tastegeo', options, rest), rest);
    // 두 번째 — 모두 있는 대상에 덮어쓰기(PUT). 서버 시험은 첫 파일 다음에 이어 보낸다.
    const all: RestTarget = { exists: async () => true, send: rest.send };
    const before = sent.length;
    const overwrite = { ...options, conflict: 'overwrite' as const };
    await applyImport(bundle, 'tastegeo', overwrite, await planImport(bundle, 'tastegeo', overwrite, all), all);
    for (const [name, requests] of [['import-into-tastegeo.json', sent.slice(0, before)], ['import-overwrite-into-tastegeo.json', sent.slice(before)]] as const) {
      const fixture = new URL(`./fixtures/${name}`, import.meta.url);
      const text = `${JSON.stringify(requests, null, 2)}\n`;
      if (process.env.UPDATE_FIXTURES === '1') writeFileSync(fixture, text);
      assert.equal(readFileSync(fixture, 'utf8').replace(/\r\n/g, '\n'), text, name);
    }
  });
});

describe('settings beyond the catalog on import', () => {
  const extras = (): CatalogBundle => ({
    ...geoserverBundle(),
    services: [{ service: 'wms', enabled: true, title: '지도', abstract: '요약', serviceLevel: null, maxFeatures: null }],
    gridSets: [{ name: 'city', epsg: 5186, originX: 0, originY: 0, tilesWide: 1, tilesHigh: 1, resolution: 1024, maxLevel: 2 }],
    tileLayers: [{ layer: 'topp:roads', expireSeconds: 3600, quotaBytes: 1024 }],
    dataRules: [{ rule: 'topp.roads.r', roles: ['ROLE_A'] }],
  });
  const overwrite = (stores: ImportOptions['stores'] = {}): ImportOptions => ({ conflict: 'overwrite', stores });

  it('takes data rules into a TASTEGEO that serves /rest/security/acl/layers', async () => {
    const sent: Array<{ method: string; path: string; body: string }> = [];
    const rest: RestTarget = {
      exists: async () => false,
      read: async (path) => (path === '/rest/security/acl/layers.json' ? '{}' : null),
      send: async (method, path, body) => { sent.push({ method, path, body }); return { ok: true, status: 200, message: '' }; },
    };
    const bundle: CatalogBundle = { ...emptyBundle({ name: 'gs', kind: 'geoserver' }, { kind: 'server' }), dataRules: [{ rule: 'topp.roads.r', roles: ['ROLE_A'] }] };
    const plan = await planImport(bundle, 'tastegeo', overwrite(), rest);
    assert.deepEqual(actions(plan), ['datarule topp.roads.r create']);
    await applyImport(bundle, 'tastegeo', overwrite(), plan, rest);
    assert.deepEqual(sent.map((one) => [one.method, one.path, JSON.parse(one.body)]), [['POST', '/rest/security/acl/layers.json', { 'topp.roads.r': 'ROLE_A' }]]);
  });

  it('carries the contact: fills an empty one, keeps or replaces another, and undoes it', async () => {
    let stored: Record<string, string> = {};
    const rest = {
      exists: async () => false,
      read: async (path: string) => (path === '/rest/settings/contact.json' ? JSON.stringify({ contact: stored }) : null),
      send: async (method: string, path: string, body: string) => {
        assert.equal(`${method} ${path}`, 'PUT /rest/settings/contact');
        stored = Object.fromEntries(Object.entries(JSON.parse(body).contact as Record<string, string>).filter(([, value]) => value));
        return { ok: true, status: 200, message: '' };
      },
      remove: async () => ({ ok: true, status: 200, message: '' }),
    };
    const reader = { json: async () => ({ contact: stored }), text: async () => '' };
    const source = { json: async (path: string) => { if (path === '/rest/settings/contact.json') return { contact: { contactOrganization: '지도과', addressCity: ' ', welcome: 'hi' } }; throw new Error('404'); }, text: async () => '' };
    const bundle = parseBundle(JSON.parse(JSON.stringify(await exportBundle(source, { name: 'gs', kind: 'geoserver' }, { kind: 'server' }))))!;
    assert.deepEqual(bundle.contact, { contactOrganization: '지도과' });
    const plan = await planImport(bundle, 'tastegeo', skip(), rest);
    assert.deepEqual(actions(plan), ['contact contact update']);
    const before = await captureBefore(bundle, plan, reader, { name: 'tg', kind: 'tastegeo' });
    await applyImport(bundle, 'tastegeo', skip(), plan, rest);
    assert.deepEqual(stored, { contactOrganization: '지도과' });
    const record = { id: 'x', createdAt: '', user: null, server: { id: 'tg', name: 'tg', kind: 'tastegeo' as const }, label: '', created: [], before, summary: { ok: 1, failed: 0 }, undoneAt: null };
    assert.deepEqual((await snapshotChanges(record, reader, rest)).diff.map((one) => [one.key, one.state, one.fields]), [['contact', 'changed', ['contactOrganization']]]);
    assert.equal((await undoImport(record, rest)).every((one) => one.ok), true);
    assert.deepEqual(stored, {});

    stored = { contactOrganization: '다른 기관', contactVoice: '02' };
    assert.deepEqual(actions(await planImport(bundle, 'tastegeo', skip(), rest)), ['contact contact skip']);
    await applyImport(bundle, 'tastegeo', overwrite(), await planImport(bundle, 'tastegeo', overwrite(), rest), rest);
    assert.deepEqual(stored, { contactOrganization: '지도과' });
    assert.deepEqual(actions(await planImport(bundle, 'tastegeo', skip(), { ...rest, read: async () => null })), ['contact contact blocked']);
  });

  it('carries the charset a Shapefile store was given, but not the one GeoServer fills in', () => {
    const store = (charset?: string) => ({ workspace: 'topp', name: 's', kind: 'shapefile' as const, type: 'Shapefile', params: { url: 'file:a.shp', ...(charset ? { charset } : {}) } });
    assert.deepEqual(['EUC-KR', 'x-windows-949', 'UTF-8', 'ISO-8859-1', 'Shift_JIS', undefined].map((one) => charsetFor(store(one), 'tastegeo')), ['EUC-KR', 'x-windows-949', 'UTF-8', undefined, undefined, undefined]);
    assert.equal(charsetFor(store('Shift_JIS'), 'geoserver'), 'Shift_JIS');
  });

  it('writes services, gridsets and tile policies into TASTEGEO, and blocks data rules on an old one', async () => {
    const { rest, sent } = target();
    const options = overwrite({ [storeKeyOf('datastore', 'topp', 'pg')]: { secretReference: 'TOPP_PG' } });
    const plan = await planImport(extras(), 'tastegeo', options, rest);
    assert.deepEqual(actions(plan).slice(-4), ['service WMS update', 'gridset city create', 'tilelayer topp:roads update', 'datarule topp.roads.r blocked']);
    await applyImport(extras(), 'tastegeo', options, plan, rest);
    const by = (path: string) => sent.find((one) => one.path === path);
    assert.deepEqual(JSON.parse(by('/rest/services/wms/settings.json')!.body), { wms: { enabled: true, title: '지도', abstract: '요약' } });
    assert.equal(by('/gwc/rest/gridsets/city.json')?.method, 'PUT');
    assert.deepEqual(JSON.parse(by('/gwc/rest/layers/topp:roads.json')!.body), { GeoServerLayer: { name: 'topp:roads', expireCache: 3600, tastegeo: { quotaBytes: 1024 } } });
    assert.ok(!sent.some((one) => one.path.includes('/security/')));
    assert.equal((await planImport(extras(), 'tastegeo', skip(), rest)).find((one) => one.category === 'service')?.action, 'skip', 'services change only on overwrite');
  });

  it('writes a TASTEGEO bundle\'s extras into GeoServer: GWC XML, expiry only, rules', async () => {
    const sent: Array<{ method: string; path: string; body: string }> = [];
    const existing = ['/rest/workspaces/topp/layers/roads.json', '/gwc/rest/layers/topp:roads.xml'];
    const rest: RestTarget = {
      exists: async (path) => existing.includes(path),
      read: async (path) => (path === '/rest/security/acl/layers.json' ? JSON.stringify({ 'topp.roads.r': 'OLD' }) : path.endsWith('topp:roads.xml') ? '<GeoServerLayer><name>topp:roads</name><enabled>true</enabled></GeoServerLayer>' : null),
      send: async (method, path, body) => { sent.push({ method, path, body }); return { ok: true, status: 200, message: '' }; },
    };
    const bundle: CatalogBundle = { ...emptyBundle({ name: 'tg', kind: 'tastegeo' }, { kind: 'server' }), services: extras().services, gridSets: extras().gridSets, tileLayers: extras().tileLayers, dataRules: [...extras().dataRules, { rule: 'topp.*.w', roles: ['ADMIN'] }] };
    const plan = await planImport(bundle, 'geoserver', overwrite(), rest);
    assert.deepEqual(actions(plan), ['service WMS update', 'gridset city create', 'tilelayer topp:roads update', 'datarule topp.roads.r update', 'datarule topp.*.w create']);
    assert.match(plan.find((one) => one.category === 'tilelayer')?.reason ?? '', /용량 한도/);
    await applyImport(bundle, 'geoserver', overwrite(), plan, rest);
    assert.deepEqual(JSON.parse(sent[0].body), { wms: { enabled: true, title: '지도', abstrct: '요약' } });
    assert.equal(sent[1].method, 'POST');
    assert.match(sent[1].body, /^<gridSet><name>city<\/name><srs><number>5186<\/number>/);
    assert.equal(sent[2].body, '<GeoServerLayer><name>topp:roads</name><enabled>true</enabled><expireCache>3600</expireCache></GeoServerLayer>');
    assert.deepEqual([sent[3].method, JSON.parse(sent[3].body)], ['POST', { 'topp.*.w': 'ADMIN' }]);
    assert.deepEqual([sent[4].method, JSON.parse(sent[4].body)], ['PUT', { 'topp.roads.r': 'ROLE_A' }]);
  });
});
