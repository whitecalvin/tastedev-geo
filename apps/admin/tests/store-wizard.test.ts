import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
  EMPTY_POSTGIS, fileUrl, initialPublishItems, nameProblem, normalizeDataPath, parseResourceDirectory, publishProblems, publishRequest,
  storeProblems, storeRequest, suggestName, type WizardInput,
} from '@/lib/tastegeo/store-wizard';

const base: WizardInput = { serverKind: 'tastegeo', choice: 'shapefile', workspace: 'demo', storeName: 'roads', path: 'vectors/roads', postgis: EMPTY_POSTGIS };

describe('store wizard', () => {
  it('keeps file paths inside the data directory', () => {
    assert.equal(normalizeDataPath('vectors\\roads/'), 'vectors/roads');
    assert.equal(normalizeDataPath('./a/./b.gpkg'), 'a/b.gpkg');
    for (const bad of ['', '../etc', 'a/../../b', '/abs/path', 'C:/data', 'C:\\data', '\\\\host\\share']) assert.equal(normalizeDataPath(bad), null, bad);
    assert.equal(fileUrl('rasters/dem.tif'), 'file:rasters/dem.tif');
    assert.throws(() => fileUrl('../x.tif'));
  });

  it('builds TASTEGEO documents: env variable name for PostGIS, file URL for files', () => {
    const postgis = storeRequest({ ...base, choice: 'postgis', storeName: 'pg', postgis: { ...EMPTY_POSTGIS, variable: 'POSTGIS_URL', schema: 'transport' } });
    assert.equal(postgis.resource, 'datastores');
    assert.deepEqual(postgis.payload, { dataStore: { name: 'pg', workspace: { name: 'demo' }, type: 'PostGIS', connectionParameters: { secretReference: { string: 'POSTGIS_URL' }, schema: { string: 'transport' } } } });
    // env: 접두어를 붙이지 않는다 — 서버는 대문자 변수 이름만 받는다.
    assert.doesNotMatch(JSON.stringify(postgis.payload), /env:/);

    const shape = storeRequest(base);
    assert.deepEqual(shape.payload, { dataStore: { name: 'roads', workspace: { name: 'demo' }, type: 'Shapefile', connectionParameters: { url: { string: 'file:vectors/roads' } } } });
    const tiff = storeRequest({ ...base, choice: 'geotiff', storeName: 'dem', path: 'rasters/dem.tif' });
    assert.equal(tiff.resource, 'coverage-stores');
    assert.deepEqual(tiff.payload, { coverageStore: { name: 'dem', workspace: { name: 'demo' }, type: 'GeoTIFF', enabled: true, url: 'file:rasters/dem.tif' } });
  });

  it('builds GeoServer documents with connectionParameters entries', () => {
    const postgis = storeRequest({ ...base, serverKind: 'geoserver', choice: 'postgis', storeName: 'pg', postgis: { ...EMPTY_POSTGIS, host: 'db', database: 'gis', user: 'reader', password: 'p' } });
    const entries = (postgis.payload as { dataStore: { connectionParameters: { entry: Array<{ '@key': string; $: string }> } } }).dataStore.connectionParameters.entry;
    assert.deepEqual(Object.fromEntries(entries.map((one) => [one['@key'], one.$])), { dbtype: 'postgis', host: 'db', port: '5432', database: 'gis', schema: 'public', user: 'reader', passwd: 'p' });
    const gpkg = storeRequest({ ...base, serverKind: 'geoserver', choice: 'geopackage', path: 'pkg/demo.gpkg' });
    assert.deepEqual((gpkg.payload as { dataStore: { connectionParameters: unknown } }).dataStore.connectionParameters, { entry: [{ '@key': 'dbtype', $: 'geopkg' }, { '@key': 'database', $: 'file:pkg/demo.gpkg' }] });
  });

  it('checks each step before sending', () => {
    assert.deepEqual(storeProblems(base), []);
    assert.ok(storeProblems({ ...base, workspace: '' }).some((one) => one.includes('워크스페이스')));
    assert.ok(storeProblems({ ...base, path: '../x' }).length > 0);
    assert.ok(storeProblems({ ...base, choice: 'postgis', postgis: { ...EMPTY_POSTGIS, variable: 'env:POSTGIS_URL' } }).some((one) => one.includes('환경 변수')));
    assert.ok(storeProblems({ ...base, serverKind: 'geoserver', choice: 'postgis', postgis: EMPTY_POSTGIS }).some((one) => one.includes('호스트')));
    assert.equal(nameProblem('1bad'), '이름은(는) 영문 · 숫자 · _ · . · - 만, 첫 글자는 영문이나 _ 로(160자까지).');
    assert.equal(suggestName('도로 roads 2024'), 'roads_2024');
    assert.deepEqual(publishProblems([{ name: 'a', nativeName: 'a', srs: 'EPSG:5186' }]), []);
    assert.equal(publishProblems([{ name: 'a', nativeName: 'a', srs: '4326' }, { name: 'a', nativeName: '', srs: 'EPSG:4326' }]).length, 3);
  });

  it('prepares publish rows and requests', () => {
    assert.deepEqual(initialPublishItems('shapefile', 'v', ['roads.shp', 'rivers.shp']).map((one) => one.nativeName), ['roads', 'rivers']);
    assert.deepEqual(initialPublishItems('geotiff', 'rasters/dem.tif', []), [{ name: 'dem', nativeName: 'dem', srs: 'EPSG:4326' }]);
    assert.deepEqual(publishRequest('postgis', { name: 'roads', nativeName: 'roads', srs: 'epsg:5186' }), { resource: 'feature-types', payload: { featureType: { name: 'roads', nativeName: 'roads', srs: 'EPSG:5186' } } });
    assert.equal(publishRequest('geotiff', { name: 'dem', nativeName: 'dem', srs: 'EPSG:4326' }).resource, 'coverages');
  });

  it('reads TASTEGEO and GeoServer directory listings', () => {
    assert.deepEqual(parseResourceDirectory({ ResourceDirectory: { name: 'data', children: { child: [{ name: 'roads.shp', type: 'resource' }, { name: 'vectors', type: 'directory' }] } } }), [
      { name: 'vectors', directory: true }, { name: 'roads.shp', directory: false },
    ]);
    assert.deepEqual(parseResourceDirectory({ ResourceDirectory: { children: { child: { name: 'styles', link: { type: 'application/json' } } } } }), [{ name: 'styles', directory: true }]);
    assert.deepEqual(parseResourceDirectory(null), []);
  });
});
