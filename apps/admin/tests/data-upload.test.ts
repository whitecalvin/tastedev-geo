import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { suggestStoreName, uploadApiUrl, uploadKindOf, uploadPath, validName } from '../lib/tastegeo/data-upload.ts';

describe('data upload', () => {
  it('picks the REST upload by file kind and names the store after the file', () => {
    assert.equal(uploadKindOf('Roads.ZIP'), 'shapefile');
    assert.equal(uploadKindOf('a.gpkg'), 'geopackage');
    assert.equal(uploadKindOf('a.parquet'), 'geoparquet');
    assert.equal(uploadPath('topp', 'roads', 'geoparquet'), '/rest/workspaces/topp/datastores/roads/file.parquet');
    assert.equal(uploadKindOf('dem.tiff'), 'geotiff');
    assert.equal(uploadKindOf('a.txt'), null);
    assert.equal(suggestStoreName('서울 도로 2026.zip'), '서울_도로_2026');
    assert.equal(suggestStoreName('seoul roads.zip'), 'seoul_roads');
    assert.equal(uploadPath('topp', 'roads', 'shapefile'), '/rest/workspaces/topp/datastores/roads/file.shp');
    assert.equal(uploadPath('topp', 'dem', 'geotiff'), '/rest/workspaces/topp/coveragestores/dem/file.geotiff');
    assert.equal(uploadPath('topp', '../x', 'geopackage'), null);
    assert.ok(!validName('a..b') && validName('a.b'));
    assert.equal(uploadApiUrl('topp', 'roads', 'geopackage', false), '/api/tastegeo/catalog/upload?workspace=topp&store=roads&kind=geopackage&configure=none');
  });
});
