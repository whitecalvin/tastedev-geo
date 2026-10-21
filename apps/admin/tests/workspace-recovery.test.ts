import assert from 'node:assert/strict';
import { test } from 'node:test';
import { initialRecoveryStatus, recoveryRequest, recoveryStatus } from '@/lib/workspace-recovery';
import { workspaceDrafts, type WorkspaceDraft } from '@/lib/workspace-drafts';
import { editStorageKey } from '@/lib/edit-storage';
import { publicationSteps } from '@/lib/help/publication';
const feature: WorkspaceDraft = { id: 's|/admin/catalog/layers/view?workspace=w&name=l', href: '/admin/catalog/layers/view?workspace=w&name=l', name: 'l', label: '피처 편집', keys: [], snapshots: [], canDiscard: false, recovery: { kind: 'feature', layer: 'w:l', key: 'request-1', generation: 'g1' } };
test('recovery requests use only original keys, owner and connection; never a prepare or action endpoint', () => {
  const spec = recoveryRequest(feature, 'alice', 's')!;
  const query = new URL(spec.url, 'https://example.invalid').searchParams;
  assert.equal(query.get('key'), 'request-1'); assert.equal(query.get('generation'), 'g1'); assert.equal(query.get('layer'), 'w:l'); assert(!query.has('prepare'));
  assert.equal(spec.headers['x-tastegeo-draft-owner'], 'alice'); assert.equal(spec.headers['x-tastegeo-server-id'], 's');
  assert.equal(initialRecoveryStatus(feature).state, 'required'); assert.equal(recoveryRequest({ ...feature, recovery: undefined }, 'alice', 's'), null);
});
test('feature result handling preserves ambiguity and rejects invalid or mismatched completion', () => {
  assert.equal(recoveryStatus(feature, 200, { key: 'request-1', state: 'completed', result: { inserted: 1, updated: 0, deleted: 0 } }).state, 'completed');
  assert.equal(recoveryStatus(feature, 200, { key: 'another', state: 'completed', result: { inserted: 1, updated: 0, deleted: 0 } }).state, 'unavailable');
  assert.equal(recoveryStatus(feature, 200, { key: 'request-1', state: 'completed', result: { inserted: -1, updated: 0, deleted: 0 } }).state, 'unavailable');
  assert.equal(recoveryStatus(feature, 200, { key: 'request-1', state: 'unconfirmed' }).state, 'unconfirmed');
  assert.equal(recoveryStatus(feature, 200, { key: 'request-1', state: 'blocked' }).state, 'conflict');
  assert.equal(recoveryStatus(feature, 404, null).state, 'unconfirmed'); assert.equal(recoveryStatus(feature, 503, null).state, 'unavailable');
});
test('pending feature pointer wins regardless of storage enumeration order', () => {
  const tab = feature.id;
  for (const reverse of [false, true]) {
    const data = [[editStorageKey('a', tab, 'layerDetail.editSave'), JSON.stringify({ key: 'kept', generation: 'g' })], [editStorageKey('a', tab, 'layerDetail.edit'), JSON.stringify({ changes: [{}] })]];
    if (reverse) data.reverse();
    const [entry] = workspaceDrafts({ length: data.length, key: i => data[i]?.[0] ?? null, getItem: key => data.find(one => one[0] === key)?.[1] ?? null }, 'a', 's');
    assert.equal(entry.recovery?.kind, 'feature'); assert.equal((entry.recovery as { key: string }).key, 'kept'); assert.equal(entry.canDiscard, false);
  }
});
const publication: WorkspaceDraft = { ...feature, recovery: { kind: 'publication', id: 'p1', targetRevision: 't1' } };
test('publication classifies original record progress, confirmed pending receipts and all completed steps', () => {
  const body = { targetRevision: 't1', record: { id: 'p1', steps: { workspace: { state: 'pending' } } }, operationResults: { workspace: { status: 201, found: true } } };
  assert.equal(recoveryStatus(publication, 200, body).title, '서버 처리 완료 · 단계 확인 필요');
  assert.equal(recoveryStatus(publication, 200, { ...body, operationResults: {} }).state, 'unconfirmed');
  assert.equal(recoveryStatus(publication, 200, { targetRevision: 't1', record: { id: 'p1', steps: {} } }).state, 'progress');
  assert.equal(recoveryStatus(publication, 200, { targetRevision: 't1', record: { id: 'p1', steps: Object.fromEntries(publicationSteps.map(step => [step, { state: 'done' }])) } }).state, 'completed');
});
test('publication blocks target changes and deleted/current unavailable resources without exposing raw messages', () => {
  const body = { targetRevision: 't1', record: { id: 'p1', steps: {} }, message: 'private-canary' };
  assert.equal(recoveryStatus(publication, 200, { ...body, targetRevision: 'changed' }).state, 'conflict');
  assert.equal(recoveryStatus(publication, 200, { ...body, currentLayerStatus: 404 }).state, 'conflict');
  assert.equal(recoveryStatus(publication, 200, { ...body, currentLayerChanged: true }).state, 'conflict');
  assert.equal(recoveryStatus(publication, 200, { ...body, currentLayerStatus: 503 }).state, 'unavailable');
  assert.equal(recoveryStatus(publication, 200, { ...body, record: { id: 'other', steps: {} } }).state, 'unavailable');
  assert(!JSON.stringify(recoveryStatus(publication, 503, body)).includes('private-canary'));
});
