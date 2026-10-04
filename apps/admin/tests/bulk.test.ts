import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { bulkKind, deleteRequest, recurseHint, styleChoices, styleRequest } from '@/lib/tastegeo/bulk';

describe('bulk actions', () => {
  it('only groups items of one kind', () => {
    assert.equal(bulkKind([{ resource: 'layers', name: 'a' }, { resource: 'layers', name: 'b' }]), 'layers');
    assert.equal(bulkKind([{ resource: 'layers', name: 'a' }, { resource: 'styles', name: 'b' }]), null);
    assert.equal(bulkKind([]), null);
  });

  it('builds delete and default-style requests for the admin API', () => {
    assert.deepEqual(deleteRequest({ resource: 'feature-types', workspace: 'sf', store: 'pg', name: 'a b' }, true), { method: 'DELETE', url: '/api/tastegeo/catalog/feature-types/a%20b?workspace=sf&store=pg&recurse=true' });
    assert.deepEqual(deleteRequest({ resource: 'global-styles', name: 'point' }, false), { method: 'DELETE', url: '/api/tastegeo/catalog/global-styles/point' });
    const style = styleRequest({ resource: 'layers', workspace: 'sf', name: 'roads' }, 'sf:thick');
    assert.equal(style.url, '/api/tastegeo/catalog/layers/roads?workspace=sf');
    assert.deepEqual(JSON.parse(style.body!), { payload: { layer: { defaultStyle: { name: 'sf:thick' } } } });
    assert.throws(() => styleRequest({ resource: 'styles', name: 'x' }, 'y'));
  });

  it('lists workspace styles first, then global ones, without duplicates', () => {
    assert.deepEqual(styleChoices([{ workspace: 'sf', names: ['thick', 'a'] }, { workspace: 'sf', names: ['a'] }], ['point', 'line']), [
      { value: 'sf:a', label: 'a (sf)' }, { value: 'sf:thick', label: 'thick (sf)' }, { value: 'line', label: 'line (전역)' }, { value: 'point', label: 'point (전역)' },
    ]);
    assert.ok(recurseHint('datastores'));
    assert.equal(recurseHint('styles'), null);
  });
});
