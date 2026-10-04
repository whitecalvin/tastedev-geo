import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { applyForm, formProblems, formValues, hasForm } from '@/lib/tastegeo/resource-forms';

describe('catalog forms', () => {
  it('reads form values from REST documents', () => {
    const doc = { featureType: { name: 'roads', nativeName: 'road_table', title: '도로', srs: 'EPSG:5186', keywords: { string: ['roads', '도로'] }, enabled: true, attributes: { attribute: [{ name: 'geom' }] } } };
    assert.deepEqual(formValues('feature-types', doc), { name: 'roads', nativeName: 'road_table', title: '도로', abstract: '', srs: 'EPSG:5186', keywords: 'roads, 도로', enabled: true });
    assert.deepEqual(formValues('layers', { layer: { defaultStyle: { name: 'topp:line' }, queryable: true } }), { defaultStyle: 'topp:line', queryable: true, opaque: false, enabled: false });
    assert.ok(hasForm('workspaces') && !hasForm('styles'));
  });

  it('writes only its own paths and keeps the rest of the document', () => {
    const doc = { featureType: { name: 'roads', title: 'old', attributes: { attribute: [{ name: 'geom' }] }, keywords: { string: ['a'] } } };
    const next = applyForm('feature-types', doc, { title: '새 제목', abstract: '', keywords: 'x, y ,', enabled: true, srs: 'EPSG:4326' }) as { featureType: Record<string, unknown> };
    assert.equal(next.featureType.title, '새 제목');
    assert.deepEqual(next.featureType.keywords, { string: ['x', 'y'] });
    assert.deepEqual(next.featureType.attributes, { attribute: [{ name: 'geom' }] });
    assert.equal(next.featureType.enabled, true);
    assert.ok(!('abstract' in next.featureType));
    assert.equal(doc.featureType.title, 'old');
    const layer = applyForm('layers', {}, { defaultStyle: 'point', queryable: false }) as { layer: { defaultStyle: { name: string }; queryable: boolean } };
    assert.deepEqual(layer, { layer: { defaultStyle: { name: 'point' }, queryable: false } });
  });

  it('checks names, addresses, coordinate systems and choices', () => {
    assert.deepEqual(formProblems('workspaces', { name: '1bad', isolated: false }, 'create').map((one) => one.field), ['name']);
    assert.deepEqual(formProblems('workspaces', { name: '', isolated: false }, 'edit'), []);
    assert.deepEqual(formProblems('namespaces', { prefix: 'ok', uri: 'not a uri' }, 'create').map((one) => one.field), ['uri']);
    assert.deepEqual(formProblems('feature-types', { name: 'roads', srs: '5186' }, 'create').map((one) => one.field), ['srs']);
    assert.deepEqual(formProblems('coverage-stores', { name: 'dem', type: 'NetCDF', url: 'file:data/a.nc' }, 'create').map((one) => one.field), ['type']);
    assert.deepEqual(formProblems('layers', { defaultStyle: '' }, 'edit').map((one) => one.field), ['defaultStyle']);
  });
});
