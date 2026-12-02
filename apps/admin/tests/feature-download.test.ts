import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { featureDownload, featureDownloadHref } from '../lib/tastegeo/feature-download.ts';

describe('feature download', () => {
  it('asks WFS GetFeature for the chosen format and names the file after the layer', () => {
    const shape = featureDownload('topp:states', 'shape-zip');
    assert.equal(shape?.query.get('OUTPUTFORMAT'), 'SHAPE-ZIP');
    assert.equal(shape?.query.get('TYPENAMES'), 'topp:states');
    assert.equal(shape?.query.get('REQUEST'), 'GetFeature');
    assert.equal(shape?.filename, 'states.zip');
    assert.equal(featureDownload('topp:states', 'geopackage')?.filename, 'states.gpkg');
    assert.equal(featureDownload('topp:states', 'geoparquet')?.filename, 'states.parquet');
    assert.equal(featureDownload('topp:states', 'kml')?.query.get('OUTPUTFORMAT'), 'application/vnd.google-earth.kml+xml');
    assert.equal(featureDownload('topp:states', 'excel')?.filename, 'states.xlsx');
    assert.equal(featureDownload('topp:states', 'excel')?.query.get('OUTPUTFORMAT'), 'excel2007');
    assert.equal(featureDownload('topp:states', 'dxf')?.filename, 'states.dxf');
    assert.equal(featureDownload('topp:states', 'flatgeobuf')?.query.get('OUTPUTFORMAT'), 'application/flatgeobuf');
    assert.equal(featureDownload('topp:states', 'exe'), null);
    assert.equal(featureDownloadHref('topp:states', 'csv'), '/api/tastegeo/features/download?layer=topp%3Astates&format=csv');
  });
});
