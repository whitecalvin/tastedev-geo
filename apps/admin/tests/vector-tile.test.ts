import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { hasVectorTiles, vectorTileQuery, vectorTileTemplate } from '@/lib/tastegeo/vector-tile';

describe('vector tile preview', () => {
  it('finds the MVT format and builds the tile template', () => {
    assert.ok(hasVectorTiles(['image/png', 'application/vnd.mapbox-vector-tile']));
    assert.ok(!hasVectorTiles(['image/png']));
    assert.equal(vectorTileTemplate('topp:roads'), '/api/tastegeo/vector-tile?layer=topp%3Aroads&z={z}&x={x}&y={y}');
  });

  it('turns z/x/y into a WMTS GetTile and refuses tiles outside the matrix', () => {
    const query = vectorTileQuery(new URLSearchParams({ layer: 'topp:roads', z: '3', x: '5', y: '2' }));
    assert.equal(query?.get('TILEMATRIX'), 'EPSG:900913:3');
    assert.equal(query?.get('TILEROW'), '2');
    assert.equal(query?.get('TILECOL'), '5');
    assert.equal(query?.get('FORMAT'), 'application/vnd.mapbox-vector-tile');
    assert.equal(vectorTileQuery(new URLSearchParams({ layer: 'topp:roads', z: '3', x: '8', y: '0' })), null);
    assert.equal(vectorTileQuery(new URLSearchParams({ layer: 'a/b', z: '0', x: '0', y: '0' })), null);
    assert.equal(vectorTileQuery(new URLSearchParams({ layer: 'topp:roads', z: '31', x: '0', y: '0' })), null);
  });
});
