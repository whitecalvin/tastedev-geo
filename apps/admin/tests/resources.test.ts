import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { extractResourceList, resourcePath } from '@/lib/tastegeo/resources';

describe('resource paths', () => {
  it('encodes every dynamic segment', () => {
    assert.equal(resourcePath('feature-types', { workspace: 'demo space', store: 'main/store' }, 'road?'), '/rest/workspaces/demo%20space/datastores/main%2Fstore/featuretypes/road%3F.json');
  });

  it('uses the raw SLD suffix only when explicitly requested', () => {
    assert.equal(resourcePath('styles', { workspace: 'demo' }, 'roads'), '/rest/workspaces/demo/styles/roads.json');
    assert.equal(resourcePath('styles', { workspace: 'demo' }, 'roads', true), '/rest/workspaces/demo/styles/roads.sld');
  });

  it('extracts the exact Rust REST wrapper', () => {
    const payload = { dataStores: { dataStore: [{ name: 'postgis', href: '/rest/example' }] } };
    assert.deepEqual(extractResourceList('datastores', payload), [{ name: 'postgis', href: '/rest/example' }]);
  });
});
