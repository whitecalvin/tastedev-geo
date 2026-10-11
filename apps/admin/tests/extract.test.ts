import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { extentWkt, extractExecuteXml, extractProblem } from '@/lib/tastegeo/extract';

describe('data extract', () => {
  it('checks requests and writes a stored gs:Download', () => {
    assert.equal(extractProblem({ layer: 'topp:states', format: 'shape-zip' }), null);
    assert.notEqual(extractProblem({ layer: 'states', format: 'shape-zip' }), null);
    assert.notEqual(extractProblem({ layer: 'topp:states', format: 'shape-zip', targetCRS: '4326' }), null);
    assert.notEqual(extractProblem({ layer: 'topp:states', format: 'shape-zip', roi: 'POINT(1 1)' }), null);
    const xml = extractExecuteXml({ layer: 'topp:states', format: 'excel', filter: "NAME = 'A&B'", targetCRS: 'EPSG:4326', roi: extentWkt([0, 0, 10.004, 20]) });
    assert.match(xml, /<ows:Identifier>gs:Download<\/ows:Identifier>/);
    assert.match(xml, /<wps:LiteralData>excel2007<\/wps:LiteralData>/);
    assert.match(xml, /NAME = 'A&amp;B'/);
    assert.match(xml, /POLYGON\(\(0 0,10 0,10 20,0 20,0 0\)\)/);
    assert.match(xml, /<wps:LiteralData>EPSG:3857<\/wps:LiteralData>/, 'the drawn region is in web mercator');
    assert.match(xml, /storeExecuteResponse="true" status="true"/);
  });
});
