import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { bundleRootLabel, bundleRootOfPath } from '@/lib/catalog-bundle/tree-root';

describe('bundle root of a tree node', () => {
  it('maps catalog nodes and leaves folders out', () => {
    assert.deepEqual(bundleRootOfPath('workspaces/topp'), { kind: 'workspace', workspace: 'topp' });
    assert.deepEqual(bundleRootOfPath('workspaces/topp/datastores/pg'), { kind: 'datastore', workspace: 'topp', store: 'pg' });
    assert.deepEqual(bundleRootOfPath('workspaces/topp/datastores/pg/roads'), { kind: 'featuretype', workspace: 'topp', store: 'pg', name: 'roads' });
    assert.deepEqual(bundleRootOfPath('workspaces/topp/coveragestores/dem/dem'), { kind: 'coverage', workspace: 'topp', store: 'dem', name: 'dem' });
    assert.deepEqual(bundleRootOfPath('workspaces/topp/layers/a%2Fb'), { kind: 'layer', workspace: 'topp', name: 'a/b' });
    assert.deepEqual(bundleRootOfPath('workspaces/topp/styles/line'), { kind: 'style', workspace: 'topp', name: 'line' });
    assert.deepEqual(bundleRootOfPath('styles/point'), { kind: 'style', workspace: null, name: 'point' });
    assert.deepEqual(bundleRootOfPath('workspaces/topp/layergroups/base'), { kind: 'layergroup', workspace: 'topp', name: 'base' });
    assert.deepEqual(bundleRootOfPath('workspaces/topp/layergroups/base/other%3Aroads'), { kind: 'layer', workspace: 'other', name: 'roads' });
    assert.deepEqual(bundleRootOfPath('workspaces/topp/layergroups/base/roads'), { kind: 'layer', workspace: 'topp', name: 'roads' });
    for (const folder of ['', 'workspaces', 'styles', 'services/wms', 'system/status', 'workspaces/topp/datastores', 'workspaces/topp/layers/a/b', '%E0%A4%A']) {
      assert.equal(bundleRootOfPath(folder), null, folder);
    }
    assert.equal(bundleRootLabel({ kind: 'featuretype', workspace: 'topp', store: 'pg', name: 'roads' }), 'topp:pg:roads');
  });
});
