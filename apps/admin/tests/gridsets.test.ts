import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { EMPTY_GRID_INPUT, finestResolution, gridInputOf, gridSetBody, gridSetProblem, parseGridSet, parseGridSetNames } from '@/lib/tastegeo/gridsets';
import { gwcPathProblem } from '@/lib/tastegeo/tile-cache';

describe('tile gridsets', () => {
  const document = { gridSet: { name: 'city-5186', epsg: 5186, originX: -30000, originY: -60000, tilesWide: 1, tilesHigh: 1, resolution: 2048, maxLevel: 12, tileWidth: 256, tileHeight: 256, builtin: false } };

  it('reads gridset lists and documents', () => {
    assert.deepEqual(parseGridSetNames(['EPSG:900913', 3, 'city']), ['EPSG:900913', 'city']);
    assert.deepEqual(parseGridSetNames('<xml/>'), []);
    const grid = parseGridSet(document);
    assert.equal(grid?.epsg, 5186);
    assert.equal(grid?.builtin, false);
    assert.equal(finestResolution(grid!), 0.5);
    assert.equal(parseGridSet({ gridSet: { name: 'x', epsg: 'no' } }), null);
    assert.deepEqual(gridSetBody(gridInputOf(grid!)), { gridSet: { name: 'city-5186', epsg: 5186, originX: -30000, originY: -60000, tilesWide: 1, tilesHigh: 1, resolution: 2048, maxLevel: 12 } });
  });

  it('checks gridset input like the server', () => {
    const good = { ...EMPTY_GRID_INPUT, name: 'city-5186', originX: '-30000', originY: '-60000', resolution: '2048', maxLevel: '12' };
    assert.equal(gridSetProblem(good), null);
    assert.ok(gridSetProblem({ ...good, name: 'bad name' }));
    assert.ok(gridSetProblem({ ...good, name: 'epsg:4326' }));
    assert.ok(gridSetProblem({ ...good, originX: '' }));
    assert.ok(gridSetProblem({ ...good, tilesWide: '0' }));
    assert.ok(gridSetProblem({ ...good, resolution: '-1' }));
    assert.ok(gridSetProblem({ ...good, maxLevel: '31' }));
    assert.ok(gridSetProblem({ ...good, tilesWide: '1024', maxLevel: '30' }));
  });

  it('opens gridset changes through the proxy', () => {
    assert.equal(gwcPathProblem(['gridsets', 'city-5186.json'], 'GET'), null);
    assert.equal(gwcPathProblem(['gridsets', 'city-5186.json'], 'PUT'), null);
    assert.equal(gwcPathProblem(['gridsets', 'city-5186.json'], 'DELETE'), null);
    assert.ok(gwcPathProblem(['layers', 'topp:roads.json'], 'DELETE'));
    assert.ok(gwcPathProblem(['gridsets.json'], 'DELETE'));
  });
});
