import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { cswAddress, cswQuery, parseCswPage } from '../lib/tastegeo/csw.ts';

const page = '<csw:GetRecordsResponse><csw:SearchResults numberOfRecordsMatched="21" numberOfRecordsReturned="2" nextRecord="3">'
  + '<csw:Record><dc:identifier>sf:roads</dc:identifier><dc:title>Roads &amp; tracks</dc:title><dc:subject>a</dc:subject><dc:subject>b</dc:subject><dct:modified>2026-04-08T22:05:57Z</dct:modified><dct:abstract>Text</dct:abstract>'
  + '<dct:references scheme="OGC:WMS">http://h/wms?service=WMS&amp;request=GetCapabilities</dct:references>'
  + '<ows:BoundingBox crs="urn:x-ogc:def:crs:EPSG:6.11:4326"><ows:LowerCorner>44.4 -103.9</ows:LowerCorner><ows:UpperCorner>44.5 -103.6</ows:UpperCorner></ows:BoundingBox></csw:Record>'
  + '<csw:Record><dc:identifier>group</dc:identifier></csw:Record></csw:SearchResults></csw:GetRecordsResponse>';

describe('CSW documents', () => {
  it('reads records with bounds as west, south, east, north', () => {
    assert.deepEqual(parseCswPage(page), {
      matched: 21,
      records: [
        { id: 'sf:roads', title: 'Roads & tracks', abstract: 'Text', subjects: ['a', 'b'], references: [{ scheme: 'OGC:WMS', url: 'http://h/wms?service=WMS&request=GetCapabilities' }], bounds: [-103.9, 44.4, -103.6, 44.5], modified: '2026-04-08T22:05:57Z' },
        { id: 'group', title: 'group', abstract: '', subjects: [], references: [], bounds: null, modified: null },
      ],
    });
    assert.equal(parseCswPage('<ows:ExceptionReport/>'), null);
  });

  it('searches for the words as typed', () => {
    assert.equal(cswQuery(' ', 1).get('constraint'), null);
    const query = cswQuery("50%_o'clock", 21);
    assert.equal(query.get('constraint'), "csw:AnyText LIKE '%50\\%\\_o''clock%'");
    assert.equal(query.get('startPosition'), '21');
  });

  it('finds the public address in the capabilities', () => {
    const xml = '<ows:Operation name="GetCapabilities"><ows:DCP><ows:HTTP><ows:Get xlink:href="http://no"/></ows:HTTP></ows:DCP></ows:Operation>'
      + '<ows:Operation name="GetRecords"><ows:DCP><ows:HTTP><ows:Get xlink:type="simple" xlink:href="http://h/csw?a=1&amp;b=2"/></ows:HTTP></ows:DCP></ows:Operation>';
    assert.equal(cswAddress(xml), 'http://h/csw?a=1&b=2');
    assert.equal(cswAddress('<nothing/>'), null);
  });
});
