import assert from 'node:assert/strict';
import test from 'node:test';
import { mapQuery } from '../lib/tastegeo/map-query';

test('map proxy preserves identical click, buffer and rendering controls', () => {
  const query = mapQuery(new URLSearchParams('request=GetFeatureInfo&layers=ne:boundary_lines&query_layers=ne:boundary_lines&bbox=1,2,3,4&i=50&j=50&buffer=5&format_options=antialias:none&service=WFS&password=private'));
  assert.equal(query.get('REQUEST'), 'GetFeatureInfo');
  assert.equal(query.get('BBOX'), '1,2,3,4');
  assert.equal(query.get('I'), '50');
  assert.equal(query.get('J'), '50');
  assert.equal(query.get('BUFFER'), '5');
  assert.equal(query.get('FORMAT_OPTIONS'), 'antialias:none');
  assert.equal(query.get('SERVICE'), 'WMS');
  assert.equal(query.has('PASSWORD'), false);
});

test('map proxy defaults and value bounds remain enforced', () => {
  const query = mapQuery(new URLSearchParams({ LAYERS: 'x'.repeat(2049), BUFFER: '0' }));
  assert.equal(query.has('LAYERS'), false);
  assert.equal(query.get('BUFFER'), '0');
  assert.equal(query.get('REQUEST'), 'GetMap');
});
