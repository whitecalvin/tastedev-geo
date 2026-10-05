import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { RestReader } from '@/lib/catalog-bundle/export';
import { applyImport, planImport, storeKeyOf, type ImportOptions } from '@/lib/catalog-bundle/import';
import { emptyBundle, type CatalogBundle } from '@/lib/catalog-bundle/model';
import { captureBefore, createdItems, snapshotChanges, undoImport, type SnapshotRecord, type UndoTarget } from '@/lib/catalog-bundle/snapshot';
import { listSnapshots, markUndone, newSnapshotId, readSnapshot, saveSnapshot } from '@/lib/catalog-bundle/snapshot-store';

const SLD = (name: string) => `<StyledLayerDescriptor><NamedLayer><Name>${name}</Name></NamedLayer></StyledLayerDescriptor>`;

function bundle(): CatalogBundle {
  return {
    ...emptyBundle({ name: 'gs', kind: 'geoserver' }, { kind: 'workspace', workspace: 'topp' }, '2026-10-05T00:00:00Z'),
    workspaces: [{ name: 'topp', uri: null }],
    styles: [{ workspace: 'topp', name: 'roads_line', sld: SLD('new') }],
    dataStores: [{ workspace: 'topp', name: 'pg', kind: 'postgis', type: 'PostGIS', params: { schema: 'public' } }],
    featureTypes: [{ workspace: 'topp', store: 'pg', name: 'roads', nativeName: 'roads', srs: 'EPSG:5186', title: '새 도로', abstract: null, keywords: [] }],
    layers: [{ workspace: 'topp', name: 'roads', defaultStyle: 'topp:roads_line', styles: [], queryable: true }],
    layerGroups: [{ workspace: 'topp', name: 'base', title: null, members: [{ layer: 'topp:roads', style: null }] }],
  };
}

// 대상: 워크스페이스 · 스타일 · 저장소 · 피처 타입 · 레이어가 있고 그룹은 없다.
const EXISTING: Record<string, unknown> = {
  '/rest/workspaces/topp.json': { workspace: { name: 'topp' } },
  '/rest/workspaces/topp/styles/roads_line.json': { style: { name: 'roads_line' } },
  '/rest/workspaces/topp/datastores/pg.json': { dataStore: { name: 'pg', type: 'PostGIS', connectionParameters: { schema: { string: 'old' } } } },
  '/rest/workspaces/topp/datastores/pg/featuretypes/roads.json': { featureType: { name: 'roads', nativeName: 'roads', srs: 'EPSG:5186', title: '옛 도로' } },
  '/rest/workspaces/topp/layers/roads.json': { layer: { name: 'roads', defaultStyle: { name: 'line' }, queryable: false } },
};
const reader: RestReader = {
  json: async (path) => { if (!(path in EXISTING)) throw new Error(`404 ${path}`); return EXISTING[path]; },
  text: async (path) => SLD(path.includes('roads_line') ? 'old' : 'x'),
};
const target = (existing: string[]) => {
  const calls: string[] = [];
  const rest: UndoTarget = {
    exists: async (path) => existing.includes(path),
    send: async (method, path) => { calls.push(`${method} ${path}`); return { ok: true, status: 200, message: '' }; },
    remove: async (path) => { calls.push(`DELETE ${path}`); return { ok: true, status: 200, message: '' }; },
  };
  return { rest, calls };
};
const options: ImportOptions = { conflict: 'overwrite', stores: { [storeKeyOf('datastore', 'topp', 'pg')]: { secretReference: 'TOPP_PG' } } };

describe('import snapshots', () => {
  it('captures what an overwrite changes and records what it creates', async () => {
    const { rest } = target(Object.keys(EXISTING));
    const plan = await planImport(bundle(), 'tastegeo', options, rest);
    const before = await captureBefore(bundle(), plan, reader, { name: 'tg', kind: 'tastegeo' });
    assert.equal(before.styles[0].sld, SLD('old'));
    assert.equal(before.featureTypes[0].title, '옛 도로');
    assert.deepEqual(before.layers, [{ workspace: 'topp', name: 'roads', defaultStyle: 'line', styles: [], queryable: false }]);
    assert.equal(before.dataStores[0].params.schema, 'old');
    assert.deepEqual(before.workspaces, [], 'workspaces are never updated');
    const results = await applyImport(bundle(), 'tastegeo', options, plan, rest);
    assert.deepEqual(createdItems(bundle(), results), [{ category: 'layergroup', key: 'topp:base', path: '/rest/workspaces/topp/layergroups/base.json' }]);
  });

  it('undoes: deletes what was created (dependents first), then restores the rest', async () => {
    const fresh = target([]);
    const freshPlan = await planImport(bundle(), 'tastegeo', options, fresh.rest);
    const created = createdItems(bundle(), await applyImport(bundle(), 'tastegeo', options, freshPlan, fresh.rest));
    assert.deepEqual(created.map((one) => one.path), [
      '/rest/workspaces/topp.json',
      '/rest/workspaces/topp/styles/roads_line.json',
      '/rest/workspaces/topp/datastores/pg.json?recurse=true',
      '/rest/workspaces/topp/datastores/pg/featuretypes/roads.json?recurse=true',
      '/rest/workspaces/topp/layergroups/base.json',
    ]);
    const before: CatalogBundle = { ...emptyBundle({ name: 'tg', kind: 'tastegeo' }, { kind: 'server' }), layers: [{ workspace: 'other', name: 'x', defaultStyle: 'line', styles: [], queryable: false }], dataStores: [{ workspace: 'other', name: 'db', kind: 'postgis', type: 'PostGIS', params: { schema: 'old' } }] };
    const record: SnapshotRecord = { id: newSnapshotId(), createdAt: '', user: null, server: { id: 'tg', name: 'tg', kind: 'tastegeo' }, label: '', created, before, summary: { ok: 5, failed: 0 }, undoneAt: null };
    const { rest, calls } = target(['/rest/workspaces/other/layers/x.json', '/rest/workspaces/other/datastores/db.json']);
    const results = await undoImport(record, rest);
    assert.deepEqual(calls, [
      'DELETE /rest/workspaces/topp/layergroups/base.json',
      'DELETE /rest/workspaces/topp/datastores/pg/featuretypes/roads.json?recurse=true',
      'DELETE /rest/workspaces/topp/datastores/pg.json?recurse=true',
      'DELETE /rest/workspaces/topp/styles/roads_line.json',
      'DELETE /rest/workspaces/topp.json',
      'PUT /rest/workspaces/other/layers/x.json',
    ]);
    const store = results.find((one) => one.category === 'datastore' && one.step === 'restore');
    assert.equal(store?.ok, false, 'store connection info is not restored');
    assert.equal(results.filter((one) => one.step === 'delete').every((one) => one.ok), true);
  });

  it('reports changes since the snapshot', async () => {
    const before: CatalogBundle = { ...emptyBundle({ name: 'tg', kind: 'tastegeo' }, { kind: 'server' }), layers: [{ workspace: 'topp', name: 'roads', defaultStyle: 'line', styles: [], queryable: true }] };
    const record: SnapshotRecord = { id: newSnapshotId(), createdAt: '', user: null, server: { id: 'tg', name: 'tg', kind: 'tastegeo' }, label: '', created: [{ category: 'layergroup', key: 'topp:base', path: '/rest/workspaces/topp/layergroups/base.json' }], before, summary: { ok: 1, failed: 0 }, undoneAt: null };
    const changes = await snapshotChanges(record, reader, { exists: async (path) => path === '/rest/workspaces/topp/layergroups/base.json' });
    assert.deepEqual(changes.diff.map((one) => [one.key, one.state, one.fields]), [['topp:roads', 'changed', ['queryable']]]);
    assert.deepEqual(changes.created.map((one) => one.exists), [true]);
  });

  it('keeps snapshots on disk, newest first, per connection', async () => {
    const directory = mkdtempSync(join(tmpdir(), 'tastegeo-snapshots-'));
    try {
      const base = { createdAt: '', user: 'admin', label: 'x', created: [], before: emptyBundle({ name: 'tg', kind: 'tastegeo' }, { kind: 'server' }), summary: { ok: 1, failed: 0 }, undoneAt: null };
      const first: SnapshotRecord = { ...base, id: newSnapshotId(1_000), server: { id: 'a', name: 'A', kind: 'tastegeo' } };
      const second: SnapshotRecord = { ...base, id: newSnapshotId(2_000), server: { id: 'b', name: 'B', kind: 'geoserver' } };
      assert.equal(await saveSnapshot(first, directory), true);
      assert.equal(await saveSnapshot(second, directory), true);
      assert.deepEqual((await listSnapshots(null, directory)).map((one) => one.id), [second.id, first.id]);
      assert.deepEqual((await listSnapshots('a', directory)).map((one) => one.id), [first.id]);
      await markUndone(first.id, '2026-10-05T01:00:00Z', directory);
      assert.equal((await readSnapshot(first.id, directory))?.undoneAt, '2026-10-05T01:00:00Z');
      assert.equal(await readSnapshot('../escape', directory), null);
    } finally { rmSync(directory, { recursive: true, force: true }); }
  });
});
