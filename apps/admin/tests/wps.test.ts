import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { exceptionText, executeXml, parseDescription, parseProcesses } from '../lib/tastegeo/wps.ts';

const capabilities = '<wps:Capabilities xmlns:wps="http://www.opengis.net/wps/1.0.0" xmlns:ows="http://www.opengis.net/ows/1.1"><wps:ProcessOfferings>'
  + '<wps:Process wps:processVersion="1.0.0"><ows:Identifier>JTS:buffer</ows:Identifier><ows:Title>Buffer</ows:Title><ows:Abstract>Grows &amp; rounds</ows:Abstract></wps:Process>'
  + '<wps:Process wps:processVersion="1.0.0"><ows:Identifier>JTS:area</ows:Identifier><ows:Title>Area</ows:Title></wps:Process>'
  + '</wps:ProcessOfferings></wps:Capabilities>';

const description = '<wps:ProcessDescriptions xmlns:wps="http://www.opengis.net/wps/1.0.0" xmlns:ows="http://www.opengis.net/ows/1.1">'
  + '<ProcessDescription wps:processVersion="1.0.0"><ows:Identifier>JTS:union</ows:Identifier><ows:Title>Union</ows:Title><ows:Abstract>Joins</ows:Abstract><DataInputs>'
  + '<Input maxOccurs="unbounded" minOccurs="2"><ows:Identifier>geom</ows:Identifier><ows:Title>Input geometries</ows:Title><ComplexData><Default><Format><MimeType>application/wkt</MimeType></Format></Default></ComplexData></Input>'
  + '<Input maxOccurs="1" minOccurs="0"><ows:Identifier>distance</ows:Identifier><ows:Title>Distance</ows:Title><LiteralData><ows:DataType ows:reference="xs:double">Double</ows:DataType><ows:AnyValue/></LiteralData></Input>'
  + '</DataInputs><ProcessOutputs><Output><ows:Identifier>result</ows:Identifier><ComplexOutput/></Output></ProcessOutputs></ProcessDescription></wps:ProcessDescriptions>';

describe('WPS documents', () => {
  it('reads processes and their inputs', () => {
    assert.deepEqual(parseProcesses(capabilities), [
      { id: 'JTS:buffer', title: 'Buffer', abstract: 'Grows & rounds' },
      { id: 'JTS:area', title: 'Area', abstract: '' },
    ]);
    const process = parseDescription(description);
    assert.equal(process?.id, 'JTS:union');
    assert.equal(process?.title, 'Union');
    assert.equal(process?.output, 'geometry');
    assert.deepEqual(process?.inputs, [
      { id: 'geom', title: 'Input geometries', kind: 'geometry', dataType: '', min: 2, max: null },
      { id: 'distance', title: 'Distance', kind: 'literal', dataType: 'Double', min: 0, max: 1 },
    ]);
    assert.equal(parseDescription('<nothing/>'), null);
    const query = parseDescription(description.replace('<ComplexOutput/>', '<ComplexOutput><Default><Format><MimeType>application/json</MimeType></Format></Default></ComplexOutput>'));
    assert.equal(query?.output, 'features', 'a feature collection output (GeoJSON only)');
    const geometry = parseDescription(description.replace('<ComplexOutput/>', '<ComplexOutput><Default><Format><MimeType>application/wkt</MimeType></Format></Default></ComplexOutput>'));
    assert.equal(geometry?.output, 'geometry');
    const count = parseDescription(description.replace('application/wkt', 'text/xml; subtype=wfs-collection/1.0'));
    assert.equal(count?.inputs[0].kind, 'features');
  });

  it('writes Execute requests and reads exceptions', () => {
    const geom = { id: 'geom', title: '', kind: 'geometry' as const, dataType: '', min: 1, max: 1 };
    const distance = { id: 'distance', title: '', kind: 'literal' as const, dataType: 'Double', min: 1, max: 1 };
    const xml = executeXml('JTS:buffer', [
      { input: geom, value: 'POINT(0 0)' },
      { input: distance, value: '2 & <3>' },
      { input: { ...distance, id: 'capStyle' }, value: '  ' },
    ], 'json');
    assert.match(xml, /<ows:Identifier>JTS:buffer<\/ows:Identifier>/);
    assert.match(xml, /<wps:ComplexData mimeType="application\/wkt"><!\[CDATA\[POINT\(0 0\)\]\]><\/wps:ComplexData>/);
    assert.match(xml, /<wps:LiteralData>2 &amp; &lt;3&gt;<\/wps:LiteralData>/);
    assert.doesNotMatch(xml, /capStyle/);
    assert.match(xml, /<wps:RawDataOutput mimeType="application\/json">/);
    assert.match(executeXml('JTS:area', [{ input: geom, value: '{"type":"Point","coordinates":[0,0]}' }], 'wkt'), /mimeType="application\/json"><!\[CDATA\[\{/);
    assert.match(executeXml('JTS:area', [{ input: geom, value: 'a]]>b' }], 'wkt'), /a]]]]><!\[CDATA\[>b/);
    assert.equal(exceptionText('<ows:ExceptionReport><ows:Exception exceptionCode="InvalidParameterValue"><ows:ExceptionText>distance is required</ows:ExceptionText></ows:Exception></ows:ExceptionReport>'), 'distance is required');
    assert.equal(exceptionText('12.5'), '12.5');
    const features = { id: 'features', title: '', kind: 'features' as const, dataType: '', min: 1, max: 1 };
    const count = executeXml('vec:Count', [{ input: features, value: ' topp:states ' }], 'wkt');
    assert.match(count, /xmlns:xlink="http:\/\/www.w3.org\/1999\/xlink"/);
    assert.match(count, /<wps:Reference mimeType="text\/xml; subtype=wfs-collection\/1.0" xlink:href="http:\/\/geoserver\/wfs\?service=WFS&amp;request=GetFeature&amp;typeName=topp%3Astates" method="GET"\/>/);
  });
});
