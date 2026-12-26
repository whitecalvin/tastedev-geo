import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { storedZip } from '@/lib/http/stored-zip';
import { dataStoreFromRest, type BundleDataStore } from '@/lib/catalog-bundle/model';
import type { CompareSide } from '@/lib/tastegeo/compare';
import { suggestSecrets, transferFile, transferParts, verifyLayer } from '@/lib/tastegeo/migration-files';

const store = (kind: BundleDataStore['kind'], params: Record<string, string>, name = 's'): BundleDataStore => ({ workspace: 'topp', name, kind, type: kind, params });
const side = (patch: Partial<CompareSide>): CompareSide => ({ server: { id: 'a', name: 'a', kind: 'geoserver' }, layer: {}, resource: {}, resourceKind: 'featuretype', hits: 3, bbox: [1, 2, 3, 4], errors: [], ...patch });

describe('GeoServer migration wizard', () => {
  it('moves only files inside the data directory', () => {
    assert.deepEqual(transferFile(store('shapefile', { url: 'file:data/shapefiles/states.shp' })), { kind: 'shapefile', path: 'data/shapefiles/states.shp' });
    assert.deepEqual(transferFile(store('geopackage', { database: 'file:./data/a.gpkg' })), { kind: 'geopackage', path: 'data/a.gpkg' });
    assert.deepEqual(transferFile({ workspace: 'nurc', name: 'dem', type: 'GeoTIFF', url: 'file:coverages/dem.tif' }), { kind: 'geotiff', path: 'coverages/dem.tif' });
    for (const url of ['file:///srv/a.shp', 'file:../a.shp', 'file:C:/a.shp', '/srv/a.shp']) assert.ok('reason' in transferFile(store('shapefile', { url })), url);
    assert.ok('reason' in transferFile(store('postgis', { host: 'db' })));
    assert.deepEqual(transferFile({ workspace: 'nurc', name: 'm', type: 'ImageMosaic', url: 'file:coverages/m' }), { kind: 'imagemosaic', path: 'coverages/m' });
    assert.ok('reason' in transferFile({ workspace: 'nurc', name: 'w', type: 'WMS', url: 'file:a' }));
  });

  it('recognizes file stores whose REST document has no type', () => {
    const document = (url: string) => ({ dataStore: { name: 'sf', connectionParameters: { entry: [{ '@key': 'url', $: url }] } } });
    assert.equal(dataStoreFromRest('sf', document('file:data/sf'))?.kind, 'shapefile');
    assert.equal(dataStoreFromRest('sf', document('file:data/a.gpkg'))?.kind, 'geopackage');
    assert.equal(dataStoreFromRest('sf', document('http://example/wfs'))?.kind, 'other');
  });

  it('takes the parts of one shapefile or of the whole folder', () => {
    const entries = ['a.shp', 'A.dbf', 'a.shx', 'a.qix', 'ab.shp', 'ab.dbf'].map((name) => ({ name, directory: false }));
    assert.deepEqual(transferParts({ kind: 'shapefile', path: 'data/x/a.shp' }, entries), { directory: 'data/x', names: ['a.shp', 'A.dbf', 'a.shx'] });
    assert.deepEqual(transferParts({ kind: 'shapefile', path: 'data/x' }, [...entries, { name: 'c.shp', directory: true }])?.names, ['a.shp', 'ab.shp', 'A.dbf', 'a.shx', 'ab.dbf']);
    assert.deepEqual(transferParts({ kind: 'shapefile', path: 'a.shp' }, []), { directory: '', names: [] });
    assert.equal(transferParts({ kind: 'geotiff', path: 'a.tif' }, entries), null);
  });

  it('takes a grid or image with its georeferencing and a mosaic without its database password', () => {
    const entries = ['usa.png', 'usa.tif', 'usa.prj', 'usa.pgw', 'other.prj', 'm_1.tif', 'm_2.tif', 'm.dbf', 'm.shp', 'indexer.properties', 'datastore.properties'].map((name) => ({ name, directory: false }));
    assert.deepEqual(transferParts({ kind: 'worldimage', path: 'img/usa.png' }, entries), { directory: 'img', names: ['usa.png', 'usa.prj', 'usa.pgw'] });
    assert.deepEqual(transferParts({ kind: 'arcgrid', path: 'dem.v1/dem.asc' }, [{ name: 'dem.asc', directory: false }, { name: 'dem.prj', directory: false }]), { directory: 'dem.v1', names: ['dem.asc', 'dem.prj'] });
    const mosaic = { directory: 'cov/m', names: ['usa.tif', 'm_1.tif', 'm_2.tif', 'm.dbf', 'indexer.properties'] };
    assert.deepEqual(transferParts({ kind: 'imagemosaic', path: 'cov/m' }, entries), mosaic);
    assert.deepEqual(transferParts({ kind: 'imagemosaic', path: 'cov/m/m.shp' }, entries), mosaic);
    assert.deepEqual(transferParts({ kind: 'imagemosaic', path: 'cov/m' }, [{ name: 'm.dbf', directory: false }])?.names, []);
    const images = ['m.shp', 'm.dbf', 'a.png', 'a.pgw', 'a.prj'].map((name) => ({ name, directory: false }));
    assert.deepEqual(transferParts({ kind: 'imagemosaic', path: 'cov/m/m.shp' }, images), { directory: 'cov/m', names: ['a.png', 'm.dbf', 'a.pgw', 'a.prj'] });
    assert.deepEqual(transferParts({ kind: 'worldimage', path: 'usa.jpeg' }, [{ name: 'usa.jpeg', directory: false }, { name: 'usa.meta', directory: false }])?.names, ['usa.jpeg', 'usa.meta']);
  });

  it('suggests one secret per database and never a password', () => {
    const { secrets, settings } = suggestSecrets([
      store('postgis', { host: 'db', port: '5433', database: 'city map', user: 'geo' }, 'one'),
      store('postgis', { host: 'db', port: '5433', database: 'city map', user: 'geo' }, 'two'),
      store('postgis', { host: 'other', database: 'city-map', user: 'geo' }, 'three'),
      store('shapefile', { url: 'file:a.shp' }, 'four'),
    ], '<PW>');
    assert.deepEqual(secrets.map((one) => one.name), ['TASTEGEO_PG_CITY_MAP', 'TASTEGEO_PG_CITY_MAP_2']);
    assert.deepEqual(secrets[0].stores, ['topp:one', 'topp:two']);
    assert.equal(secrets[0].example, 'TASTEGEO_PG_CITY_MAP=postgresql://geo:<PW>@db:5433/city%20map');
    assert.deepEqual(settings, {
      'datastore:topp:one': { secretReference: 'TASTEGEO_PG_CITY_MAP' },
      'datastore:topp:two': { secretReference: 'TASTEGEO_PG_CITY_MAP' },
      'datastore:topp:three': { secretReference: 'TASTEGEO_PG_CITY_MAP_2' },
    });
  });

  it('calls a layer the same only when everything was read and matches', () => {
    assert.equal(verifyLayer(side({}), side({ bbox: [1.0004, 2, 3, 4] })).state, 'same');
    assert.equal(verifyLayer(side({}), side({ hits: 2 })).state, 'different');
    assert.equal(verifyLayer(side({}), side({ bbox: [1.1, 2, 3, 4] })).state, 'different');
    assert.equal(verifyLayer(side({}), side({ layer: null })).state, 'missing');
    assert.equal(verifyLayer(side({}), side({ hits: null })).state, 'unknown');
    assert.equal(verifyLayer(side({ resourceKind: 'coverage', hits: null }), side({ resourceKind: 'coverage', hits: null })).state, 'same');
  });

  it('writes a zip whose directory points at its entries', async () => {
    const data = async function* (...parts: string[]) { for (const part of parts) yield new TextEncoder().encode(part); };
    const chunks: Uint8Array[] = [];
    for await (const chunk of storedZip([{ name: 'a.shp', data: data('he', 'llo') }, { name: 'a.dbf', data: data() }])) chunks.push(chunk);
    const bytes = Buffer.concat(chunks);
    assert.equal(bytes.readUInt32LE(0), 0x04034b50);
    assert.equal(bytes.subarray(35, 40).toString(), 'hello');
    assert.deepEqual([0, 4, 8, 12].map((at) => bytes.readUInt32LE(40 + at)), [0x08074b50, 0x3610a686, 5, 5]); // CRC-32 of "hello"
    const end = bytes.length - 22;
    assert.equal(bytes.readUInt32LE(end), 0x06054b50);
    assert.equal(bytes.readUInt16LE(end + 10), 2);
    const central = bytes.readUInt32LE(end + 16);
    assert.equal(bytes.readUInt32LE(central), 0x02014b50);
    assert.equal(central + bytes.readUInt32LE(end + 12), end);
    const second = bytes.readUInt32LE(central + 46 + 5 + 42);
    assert.equal(bytes.readUInt32LE(second), 0x04034b50);
    assert.equal(bytes.subarray(second + 30, second + 35).toString(), 'a.dbf');
  });
});
