import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { attributeNames, classifyQuery, parseClassifyResult } from '@/lib/tastegeo/classify';

describe('thematic classification', () => {
  it('builds the sldService query and refuses bad input', () => {
    const query = classifyQuery({ layer: 'topp:states', attribute: 'PERSONS', method: 'jenks', intervals: 5, ramp: 'blue', reverse: true });
    assert.equal(query?.toString(), 'attribute=PERSONS&method=jenks&intervals=5&ramp=blue&reverse=true');
    assert.equal(classifyQuery({ layer: 'states', attribute: 'a', method: 'jenks', intervals: 5, ramp: 'blue', reverse: false }), null, 'layer needs a workspace');
    assert.equal(classifyQuery({ layer: 'topp:states', attribute: 'a', method: 'jenks', intervals: 0, ramp: 'blue', reverse: false }), null);
    assert.equal(classifyQuery({ layer: 'topp:states', attribute: 'a', method: 'quantile', intervals: 3, ramp: 'custom', reverse: false, startColor: '#000000' }), null, 'a custom ramp needs both colours');
    assert.equal(classifyQuery({ layer: 'topp:states', attribute: 'a', method: 'quantile', intervals: 3, ramp: 'custom', reverse: false, startColor: '#000000', endColor: '#ffffff' })?.get('endColor'), '#ffffff');
  });

  it('lists attributes with numeric ones first and reads results', () => {
    const names = attributeNames({ features: [{ properties: { name: 'a', lanes: 2 } }, { properties: { toll: false, area: 1.5 } }] });
    assert.deepEqual(names, ['area', 'lanes', 'name', 'toll']);
    assert.deepEqual(attributeNames(null), []);
    const parsed = parseClassifyResult({ attribute: 'lanes', method: 'jenks', geometry: 'line', sld: '<StyledLayerDescriptor/>', rules: [{ title: '1 – 2', filter: 'x', color: '#fff', count: 3 }] });
    assert.equal(parsed?.rules[0].count, 3);
    assert.equal(parseClassifyResult({ rules: [] }), null);
  });
});
