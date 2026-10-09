import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { exceptionText, executeXml, parseDescription, parseExecutionStatus, parseExecutions, parseProcesses, validExecutionId } from '../lib/tastegeo/wps.ts';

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

  it('asks for a stored execution and reads its status documents', () => {
    const input = { id: 'geom', title: 'Geometry', kind: 'geometry' as const, dataType: '', min: 1, max: 1 };
    const xml = executeXml('JTS:area', [{ input, value: 'POINT(0 0)' }], 'wkt', true);
    assert.match(xml, /<wps:ResponseDocument storeExecuteResponse="true" status="true"><wps:Output mimeType="application\/wkt">/);
    assert.doesNotMatch(xml, /RawDataOutput/);
    const head = '<wps:ExecuteResponse xmlns:wps="http://www.opengis.net/wps/1.0.0" xmlns:ows="http://www.opengis.net/ows/1.1" statusLocation="https://x.invalid/wps?service=WPS&amp;request=GetExecutionStatus&amp;executionId=1f-00ab">';
    assert.deepEqual(parseExecutionStatus(`${head}<wps:Status><wps:ProcessAccepted>ok</wps:ProcessAccepted></wps:Status></wps:ExecuteResponse>`), { executionId: '1f-00ab', status: 'accepted', percent: 0, result: null, message: null });
    assert.equal(parseExecutionStatus(`${head}<wps:Status><wps:ProcessStarted percentCompleted="40">go</wps:ProcessStarted></wps:Status></wps:ExecuteResponse>`).percent, 40);
    const done = parseExecutionStatus(`${head}<wps:Status><wps:ProcessSucceeded>ok</wps:ProcessSucceeded></wps:Status><wps:ProcessOutputs><wps:Output><wps:Data><wps:ComplexData mimeType="application/wkt">POLYGON((0 0, 1 0, 0 0))</wps:ComplexData></wps:Data></wps:Output></wps:ProcessOutputs></wps:ExecuteResponse>`);
    assert.deepEqual([done.status, done.result], ['succeeded', 'POLYGON((0 0, 1 0, 0 0))']);
    const failed = parseExecutionStatus(`${head}<wps:Status><wps:ProcessFailed><ows:ExceptionReport><ows:Exception exceptionCode="NoApplicableCode"><ows:ExceptionText>bad &amp; broken</ows:ExceptionText></ows:Exception></ows:ExceptionReport></wps:ProcessFailed></wps:Status></wps:ExecuteResponse>`);
    assert.deepEqual([failed.status, failed.message], ['failed', 'bad & broken']);
  });

  it('reads the execution list and checks ids', () => {
    const rows = parseExecutions({ executions: [
      { id: 'a-1', process: 'JTS:area', owner: 'admin', status: 'running', percent: 140, created: '2026-10-09T00:00:00Z', finished: null },
      { id: 'b-2', process: 'JTS:area', status: 'unknown' },
    ] });
    assert.deepEqual(rows.map((one) => [one.id, one.percent, one.owner]), [['a-1', 100, 'admin']]);
    assert.deepEqual(parseExecutions(null), []);
    assert.equal(validExecutionId('1f-00ab'), true);
    assert.equal(validExecutionId('../x'), false);
  });
});
