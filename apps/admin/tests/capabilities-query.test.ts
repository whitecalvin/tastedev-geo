import assert from 'node:assert/strict';
import test from 'node:test';
import { capabilitiesQuery, capabilitiesVersion, services } from '../lib/tastegeo/capabilities.ts';

test('service settings and health probes negotiate rather than force a disabled version', () => {
  for (const id of ['wms', 'wfs', 'wcs', 'wmts'] as const) {
    const query = capabilitiesQuery(id);
    assert.equal(query.get('SERVICE'), services[id].label);
    assert.equal(query.get('REQUEST'), 'GetCapabilities');
    assert.equal(query.has('VERSION'), false);
    assert.equal([...query.keys()].length, 2);
  }
});

test('capabilities metadata uses the real root version and rejects HTTP200 exception documents', () => {
  assert.equal(capabilitiesVersion('<?xml version="1.0"?><!DOCTYPE WMT_MS_Capabilities SYSTEM "http://unfetched.invalid/wms.dtd"><WMT_MS_Capabilities version="1.1.1">', 'wms'), '1.1.1');
  assert.equal(capabilitiesVersion('<wfs:WFS_Capabilities xmlns:wfs="http://www.opengis.net/wfs" version="1.1.0">', 'wfs'), '1.1.0');
  assert.equal(capabilitiesVersion('<ows:ExceptionReport version="1.0.0"><ows:Exception exceptionCode="ServiceUnavailable"/></ows:ExceptionReport>', 'wms'), null);
  assert.equal(capabilitiesVersion('<Capabilities version="2.0.1">', 'wms'), null);
  assert.equal(capabilitiesVersion('<WMS_Capabilities title=\'version="9.9.9"\' version="1.3.0">', 'wms'), '1.3.0');
  assert.equal(capabilitiesVersion('<!DOCTYPE x [<!ENTITY v "1.3.0">]><WMS_Capabilities version="&v;">', 'wms'), null);
});
