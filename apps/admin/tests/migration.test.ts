import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
  classifyCoverageStore, classifyDataStore, classifyLayerGroup, classifyStyle, connectionParameter, insideDataDir, issueText, namesOf, verdictCounts,
} from '@/lib/tastegeo/migration';

const store = (type: string, entries: Array<[string, string]>) => ({
  dataStore: { name: 'x', type, connectionParameters: { entry: entries.map(([key, value]) => ({ '@key': key, $: value })) } },
});

describe('migration check', () => {
  it('reads GeoServer connection parameters and data_dir relative paths', () => {
    assert.equal(connectionParameter(store('PostGIS', [['dbtype', 'postgis'], ['schema', 'public']]).dataStore, 'schema'), 'public');
    assert.equal(connectionParameter({ connectionParameters: { entry: { '@key': 'url', $: 'file:data/a.shp' } } }, 'url'), 'file:data/a.shp');
    assert.ok(insideDataDir('file:data/roads/roads.shp'));
    assert.ok(!insideDataDir('file:///C:/gis/roads.shp'));
    assert.ok(!insideDataDir('file:/srv/gis/roads.gpkg'));
    assert.ok(!insideDataDir('file:../outside.shp'));
    assert.ok(!insideDataDir(null));
  });

  it('classifies stores, groups and styles like the TASTEGEO importer', () => {
    assert.equal(classifyDataStore('a:pg', store('PostGIS', [['dbtype', 'postgis']])).verdict, 'partial');
    assert.match(classifyDataStore('a:pg', store('PostGIS (JNDI)', [['dbtype', 'postgis']])).reason, /JNDI/);
    assert.equal(classifyDataStore('a:shp', store('Shapefile', [['url', 'file:data/roads.shp']])).verdict, 'supported');
    assert.equal(classifyDataStore('a:gpkg', store('GeoPackage', [['database', 'file:///D:/gis/x.gpkg']])).verdict, 'partial');
    assert.equal(classifyDataStore('a:ora', store('Oracle NG', [['dbtype', 'oracle']])).verdict, 'unsupported');
    assert.equal(classifyDataStore('a:none', null).verdict, 'unsupported');
    // type 이 빠진 REST 문서 — 확장자로 짐작.
    const untyped = classifyDataStore('topp:states', { dataStore: { connectionParameters: { entry: [{ '@key': 'url', $: 'file:data/shapefiles/states.shp' }] } } });
    assert.deepEqual([untyped.type, untyped.verdict], ['Shapefile', 'supported']);
    assert.equal(classifyCoverageStore('a:dem', { coverageStore: { type: 'GeoTIFF', url: 'file:data/dem.tif' } }).verdict, 'supported');
    assert.equal(classifyCoverageStore('a:mosaic', { coverageStore: { type: 'ImageMosaic', url: 'file:data/mosaic' } }).verdict, 'partial');
    assert.equal(classifyCoverageStore('a:nc', { coverageStore: { type: 'NetCDF', url: 'file:data/a.nc' } }).verdict, 'unsupported');
    assert.equal(classifyCoverageStore('a:grid', { coverageStore: { type: 'ArcGrid', url: 'file:data/dem.asc' } }).verdict, 'supported');
    assert.equal(classifyCoverageStore('a:photo', { coverageStore: { type: 'WorldImage', url: 'file:data/photo.png' } }).verdict, 'supported');
    assert.equal(classifyCoverageStore('a:jpeg', { coverageStore: { type: 'WorldImage', url: 'file:data/photo.jpg' } }).verdict, 'supported');
    assert.equal(classifyCoverageStore('a:gif', { coverageStore: { type: 'WorldImage', url: 'file:data/photo.gif' } }).verdict, 'unsupported');
    assert.equal(classifyLayerGroup('base', { layerGroup: { mode: 'NAMED' } }).verdict, 'supported');
    assert.equal(classifyLayerGroup('tree', { layerGroup: { mode: 'CONTAINER' } }).verdict, 'unsupported');
    assert.equal(classifyStyle('line', { style: { format: 'sld' } }).verdict, 'supported');
    assert.equal(classifyStyle('css', { style: { format: 'css' } }).type, 'CSS');
    assert.equal(classifyStyle('css', { style: { format: 'css' } }).verdict, 'partial');
    assert.equal(classifyStyle('ysld', { style: { format: 'ysld' } }).verdict, 'partial');
    assert.equal(classifyStyle('glow', { style: { format: 'mbstyle' } }).verdict, 'partial');
  });

  it('reads REST lists and counts verdicts', () => {
    assert.deepEqual(namesOf({ dataStores: { dataStore: [{ name: 'a' }, { name: 'b' }] } }, 'dataStores', 'dataStore'), ['a', 'b']);
    assert.deepEqual(namesOf({ dataStores: '' }, 'dataStores', 'dataStore'), []);
    assert.deepEqual(namesOf({ styles: { style: { name: 'only' } } }, 'styles', 'style'), ['only']);
    const items = [classifyStyle('a', null), classifyStyle('b', { style: { format: 'ysld' } })];
    assert.deepEqual(verdictCounts(items), { supported: 1, partial: 1, unsupported: 0 });
    assert.match(issueText('unsupported-datastore-type'), /PostGIS/);
    assert.equal(issueText('brand-new-code'), 'brand-new-code');
  });
});
