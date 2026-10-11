import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { packageRequestProblem, parsePackages, readableSize, suggestPackageName, validPackageFile, worldTileCount, xyzPath, type PackageRequest } from '@/lib/tastegeo/tile-packages';

const request: PackageRequest = { name: 'states', layer: 'topp:states', package: 'pmtiles', format: 'image/png', zoomStart: 0, zoomStop: 8 };

describe('tile packages', () => {
  it('checks export requests', () => {
    assert.equal(packageRequestProblem(request), null);
    assert.notEqual(packageRequestProblem({ ...request, name: 'bad name' }), null);
    assert.notEqual(packageRequestProblem({ ...request, zoomStart: 5, zoomStop: 3 }), null);
    assert.notEqual(packageRequestProblem({ ...request, format: 'image/gif' as PackageRequest['format'] }), null);
    assert.equal(suggestPackageName('topp:states 2'), 'states_2');
    assert.equal(worldTileCount(0, 2), 1 + 4 + 16);
  });

  it('reads the package list and names files', () => {
    const parsed = parsePackages({ exports: [{ id: 1, file: 'a.pmtiles', status: 'done' }], packages: [{ file: 'a.pmtiles', name: 'a', format: 'application/vnd.mapbox-vector-tile' }, { file: '../x.mbtiles' }] });
    assert.equal(parsed.exports.length, 1);
    assert.deepEqual(parsed.packages.map((one) => one.file), ['a.pmtiles']);
    assert.equal(xyzPath(parsed.packages[0]), '/tiles/a/{z}/{x}/{y}.pbf');
    assert.equal(validPackageFile('states.mbtiles'), true);
    assert.equal(validPackageFile('states.zip'), false);
    assert.equal(readableSize(1536), '1.5 KB');
  });
});
