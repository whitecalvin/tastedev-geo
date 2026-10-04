import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { compareMapHref, diffDocuments, flattenJson, imageSize, parseHits, parseLatLonBox, parseLayerNames, pixelDifference, unionBox } from '@/lib/tastegeo/compare';

describe('server compare', () => {
  it('flattens documents and lists differing paths, ignoring addresses', () => {
    const left = { layer: { name: 'roads', defaultStyle: { name: 'line', href: 'http://a/rest/styles/line.json' }, styles: [], queryable: true } };
    const right = { layer: { name: 'roads', defaultStyle: { name: 'road-line', href: 'http://b/rest/styles/road-line.json' }, queryable: true, opaque: false } };
    assert.deepEqual([...flattenJson(left).entries()], [['layer.name', 'roads'], ['layer.defaultStyle.name', 'line'], ['layer.styles', '[]'], ['layer.queryable', 'true']]);
    const rows = diffDocuments(left, right);
    assert.deepEqual(rows.filter((row) => !row.same).map((row) => [row.path, row.left, row.right]), [
      ['layer.defaultStyle.name', 'line', 'road-line'],
      ['layer.opaque', null, 'false'],
      ['layer.styles', '[]', null],
    ]);
    assert.equal(rows.find((row) => row.path === 'layer.name')?.same, true);
    assert.deepEqual(flattenJson({ a: [{ b: 1 }, 2] }), new Map([['a[0].b', '1'], ['a[1]', '2']]));
    assert.equal(diffDocuments(undefined, { a: 1 })[0].left, null);
  });

  it('reads WFS hits, bounds and layer lists from both servers', () => {
    assert.equal(parseHits('<wfs:FeatureCollection numberMatched="1234" numberReturned="0"/>'), 1234);
    assert.equal(parseHits('<wfs:FeatureCollection numberOfFeatures="7"/>'), 7);
    assert.equal(parseHits('<ows:ExceptionReport/>'), null);
    assert.deepEqual(parseLatLonBox({ featureType: { latLonBoundingBox: { minx: 126, miny: 37, maxx: 127.5, maxy: 38, crs: 'EPSG:4326' } } }), [126, 37, 127.5, 38]);
    assert.equal(parseLatLonBox({ coverage: { latLonBoundingBox: { minx: 1, miny: 1, maxx: 1, maxy: 2 } } }), null);
    assert.deepEqual(parseLayerNames({ layers: { layer: [{ name: 'b:two' }, { name: 'a:one' }] } }), ['a:one', 'b:two']);
    assert.deepEqual(parseLayerNames({ layers: { layer: { name: 'a:one' } } }), ['a:one']);
    assert.deepEqual(parseLayerNames({ layers: '' }), []);
  });

  it('draws both maps over one extent and counts differing pixels', () => {
    assert.deepEqual(unionBox([0, 0, 1, 1], [0.5, -1, 2, 0.5]), [0, -1, 2, 1]);
    assert.deepEqual(unionBox(null, [1, 2, 3, 4]), [1, 2, 3, 4]);
    assert.deepEqual(imageSize([0, 0, 2, 1]), { width: 360, height: 180 });
    assert.deepEqual(imageSize([0, 0, 1, 100]), { width: 360, height: 360 });
    const a = new Uint8ClampedArray([0, 0, 0, 255, 10, 10, 10, 255]);
    const b = new Uint8ClampedArray([0, 0, 0, 255, 200, 10, 10, 255]);
    const { ratio, mask } = pixelDifference(a, b);
    assert.equal(ratio, 0.5);
    assert.equal(mask[3], 0);
    assert.equal(mask[7], 255);
    const href = compareMapHref('srv-1', 'demo:roads', [126, 37, 127, 38], { width: 360, height: 360 });
    assert.match(href, /^\/api\/compare\/map\?server=srv-1&LAYERS=demo%3Aroads&/);
    assert.match(href, /BBOX=126%2C37%2C127%2C38/);
  });
});
