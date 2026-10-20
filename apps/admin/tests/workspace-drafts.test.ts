import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { workspaceDrafts } from '@/lib/workspace-drafts';
import { editStorageKey } from '@/lib/edit-storage';
import { sldDraftKey } from '@/lib/sld-draft';
import { publicationProgressKey } from '@/lib/help/publication-progress';

function storage(entries: [string, unknown][]) {
  const data = new Map(entries.map(([key, value]) => [key, JSON.stringify(value)]));
  return { length: data.size, key: (i: number) => [...data.keys()][i] ?? null, getItem: (key: string) => data.get(key) ?? null };
}
const editor = { mode: 'edit', name: 'draft', text: '{}', scope: {}, serverId: 'a' };
const tab = 'a|/admin/catalog/namespaces';
describe('workspace draft recovery index', () => {
  it('filters account, connection, legacy, corrupt and executable destinations', () => {
    const rows: [string, unknown][] = [
      [editStorageKey('alice', tab, 'catalog.editor.v1'), editor],
      [editStorageKey('bob', tab, 'catalog.editor.v1'), { ...editor, name: 'bob-private' }],
      [editStorageKey('alice', 'b|/admin/catalog/namespaces', 'catalog.editor.v1'), { ...editor, serverId: 'b' }],
      ['tastegeo-admin.draft:'+tab, editor],
      [editStorageKey('alice', 'a|//external.invalid/admin/catalog/namespaces', 'catalog.editor.v1'), editor],
      [editStorageKey('alice', tab+'?action=delete', 'catalog.editor.v1'), editor],
      [editStorageKey('alice', 'a|/admin/api/delete', 'catalog.editor.v1'), editor],
      [editStorageKey('alice', 'a|/admin/catalog/workspaces', 'catalog.editor.v1'), { ...editor, serverId: 'wrong' }],
    ];
    const result = workspaceDrafts(storage(rows), 'alice', 'a');
    assert.equal(result.length, 1); assert.equal(result[0].name, 'draft');
    assert.equal(workspaceDrafts(storage(rows), '', 'a').length, 0);
    assert.equal(workspaceDrafts(storage(rows), 'alice', '').length, 0);
    assert.equal(workspaceDrafts(storage(rows), 'charlie', 'a').length, 0);
  });
  it('keeps exact SLD owner/server/route and refuses clean or mismatched contracts', () => {
    const scope = { owner: 'alice', serverId: 'a', route: '|/admin/catalog/styles/edit?name=roads', create: false };
    const draft = { ...scope, workspace: null, name: 'roads', text: 'new', baseline: 'old', version: 'v1' };
    const key = sldDraftKey(scope);
    const [row] = workspaceDrafts(storage([[key, draft]]), 'alice', 'a');
    assert.equal(row.href, '/admin/catalog/styles/edit?name=roads'); assert(row.canDiscard);
    assert.equal(workspaceDrafts(storage([[key, { ...draft, text: 'old' }]]), 'alice', 'a').length, 0);
    assert.equal(workspaceDrafts(storage([[key, { ...draft, owner: 'bob' }]]), 'alice', 'a').length, 0);
  });
  it('groups feature buffers and prevents deleting an unresolved save pointer', () => {
    const tab = 'a|/admin/catalog/layers/view?workspace=alpha&name=roads';
    const editKey = editStorageKey('alice', tab, 'layerDetail.edit');
    const pendingKey = editStorageKey('alice', tab, 'layerDetail.editSave');
    const source = storage([[editKey, { changes: [{ kind: 'update' }] }], [pendingKey, { key: 'request-id' }]]);
    const [row] = workspaceDrafts(source, 'alice', 'a');
    assert.equal(row.keys.length, 2); assert.equal(row.canDiscard, false);
    assert.equal(workspaceDrafts(storage([[editKey, { changes: [] }]]), 'alice', 'a').length, 0);
  });
  it('preserves publication operation identity instead of permitting accidental duplicate creation', () => {
    const value = { owner: 'alice', serverId: 'a', config: { workspace: 'x', store: 's', layer: 'l', schema: 'public', table: 't', geometry: 'point' }, createKey: '12345678-1234-4123-8123-123456789012', recordId: null, targetRevision: null };
    const [row] = workspaceDrafts(storage([[publicationProgressKey('alice', 'a'), value]]), 'alice', 'a');
    assert.equal(row.href, '/admin/catalog/publish'); assert.equal(row.canDiscard, false);
    assert.equal(workspaceDrafts(storage([[publicationProgressKey('alice', 'a'), { ...value, owner: 'bob' }]]), 'alice', 'a').length, 0);
  });
});
