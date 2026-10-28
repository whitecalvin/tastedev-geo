import assert from 'node:assert/strict';
import { test } from 'node:test';
import { randomUUID } from 'node:crypto';
import { publicationOperationReply } from '../lib/help/publication-reply';
import { publicationServerProgress, publicationProgress } from '../lib/help/publication-progress';
import { runPublication } from '../lib/help/publication-runner';
import type { PublicationRecord } from '../lib/help/publication';

const config = { workspace: 'owned_work', store: 'pg', layer: 'points', schema: 'qa_publish', table: 'points', geometry: 'point' as const };
test('missing and failed receipt responses retain their status, while successes require a valid fingerprint', () => {
  for (const status of [404, 409, 412, 403, 503]) assert.deepEqual(publicationOperationReply(status, '<error>', true), { status, text: '' });
  for (const text of ['{}', 'null', '<html>', JSON.stringify({ resultFingerprint: 'x' })]) assert.throws(() => publicationOperationReply(200, text, true), { status: 502 });
  assert.throws(() => publicationOperationReply(200, JSON.stringify({ resultFingerprint: 'a'.repeat(64), status: 503 }), true), { status: 502 });
  assert.equal(publicationOperationReply(200, JSON.stringify({ resultFingerprint: 'a'.repeat(64), status: 201 }), true).status, 201);
});
test('fresh-browser recovery adopts authenticated server inputs and original key without credentials', () => {
  const id = randomUUID(), record = { id, config: { ...config, password: 'never-copy' } };
  const recovered = publicationServerProgress('owner', 'connection', record, 'a'.repeat(64));
  assert.deepEqual(recovered, { owner: 'owner', serverId: 'connection', config, recordId: id, createKey: id, targetRevision: 'a'.repeat(64) });
  assert.equal(publicationProgress(recovered, 'another-owner', 'connection'), null);
  assert.equal(publicationProgress(recovered, 'owner', 'another-connection'), null);
  assert.throws(() => publicationServerProgress('owner', 'connection', { ...record, id: 'bad' }, 'a'.repeat(64)));
});
test('HTTP receipt404 enables only the original pending operation key retry', async () => {
  const key = randomUUID();
  const record: PublicationRecord = { id: randomUUID(), config, owner: 'owner', serverId: 'connection', target: 'target', revision: 1, createdAt: new Date().toISOString(), steps: { workspace: { state: 'pending', operationKey: key } } };
  const writes: string[] = [];
  await runPublication(record, async (_path, init) => {
    if (init?.lookup) return publicationOperationReply(404, '{}', true);
    if (init?.method === 'POST') { writes.push(init.operationKey!); return { status: 201, text: '' }; }
    return { status: 200, text: JSON.stringify({ workspace: { name: config.workspace } }) };
  }, async () => {});
  assert.deepEqual(writes, [key]);
  assert.equal(record.steps.workspace?.operationKey, key);
  assert.equal(record.steps.workspace?.state, 'done');
});
