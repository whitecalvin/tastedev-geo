import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { layerViewHref, parseFeatureSample, parseLayerRest } from '@/lib/tastegeo/layer-detail';

describe('layer detail', () => {
  it('reads TASTEGEO and GeoServer layer documents', () => {
    assert.deepEqual(parseLayerRest({ layer: { name: 'roads', resource: { name: 'demo:roads' }, defaultStyle: { name: 'line' }, queryable: true } }), {
      name: 'roads', type: null, defaultStyle: 'line', styles: [], resource: 'demo:roads', queryable: true,
    });
    const geoserver = parseLayerRest({ layer: { name: 'roads', type: 'VECTOR', defaultStyle: { name: 'line', href: 'x' }, styles: { style: [{ name: 'a' }, { name: 'b' }] }, resource: { '@class': 'featureType', name: 'sf:roads' } } });
    assert.equal(geoserver?.type, 'VECTOR');
    assert.deepEqual(geoserver?.styles, ['a', 'b']);
    assert.equal(parseLayerRest({ layer: { name: 'x', styles: { style: { name: 'only' } } } })?.styles[0], 'only');
    assert.equal(parseLayerRest({ nope: 1 }), null);
  });

  it('turns a GeoJSON sample into an attribute table', () => {
    const sample = parseFeatureSample({
      numberMatched: 120,
      features: [
        { id: 'roads.1', properties: { name: '1번 도로', lanes: 2, meta: { a: 1 } }, geometry: { type: 'LineString' } },
        { id: 'roads.2', properties: { name: null, width: 7.5 }, geometry: { type: 'MultiLineString' } },
      ],
    });
    assert.deepEqual(sample.columns, ['id', 'name', 'lanes', 'meta', 'width']);
    assert.deepEqual(sample.rows[0], { id: 'roads.1', name: '1번 도로', lanes: '2', meta: '{"a":1}' });
    assert.equal(sample.rows[1].name, '');
    assert.deepEqual(sample.geometryTypes, ['LineString', 'MultiLineString']);
    assert.equal(sample.total, 120);
    assert.deepEqual(parseFeatureSample({ totalFeatures: '3', features: [] }), { columns: [], rows: [], geometryTypes: [], total: 3 });
    assert.equal(parseFeatureSample(null).rows.length, 0);
  });

  it('links to the detail screen', () => {
    assert.equal(layerViewHref('sf', 'roads 1'), '/admin/catalog/layers/view?workspace=sf&name=roads+1');
  });
});
