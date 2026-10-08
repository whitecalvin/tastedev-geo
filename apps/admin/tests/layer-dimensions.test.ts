import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { JSDOM } from 'jsdom';
import { findCapabilitiesLayer } from '../lib/tastegeo/layer-detail.ts';

const { DOMParser } = new JSDOM().window;

const capabilities = `<?xml version="1.0"?><WMS_Capabilities version="1.3.0" xmlns="http://www.opengis.net/wms"><Capability><Layer><Title>root</Title>
<Layer queryable="1"><Name>demo:sst</Name><Title>SST</Title>
<Dimension name="time" units="ISO8601" default="2008-11-01T00:00:00.000Z">2008-10-31T00:00:00.000Z,2008-11-01T00:00:00.000Z</Dimension>
<Dimension name="elevation" units="EPSG:5030" unitSymbol="m" default="0">0,100</Dimension>
</Layer>
<Layer queryable="1"><Name>demo:roads</Name><Title>Roads</Title></Layer>
</Layer></Capability></WMS_Capabilities>`;

describe('layer dimensions', () => {
  it('reads time and elevation values with their defaults from WMS capabilities', () => {
    const sst = findCapabilitiesLayer(capabilities, 'demo', 'sst', new DOMParser());
    assert.deepEqual(sst?.dimensions, [
      { name: 'time', units: 'ISO8601', defaultValue: '2008-11-01T00:00:00.000Z', values: ['2008-10-31T00:00:00.000Z', '2008-11-01T00:00:00.000Z'] },
      { name: 'elevation', units: 'EPSG:5030', defaultValue: '0', values: ['0', '100'] },
    ]);
    assert.deepEqual(findCapabilitiesLayer(capabilities, 'demo', 'roads', new DOMParser())?.dimensions, []);
  });
});
