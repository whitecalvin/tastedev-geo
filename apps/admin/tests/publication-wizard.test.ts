import assert from 'node:assert/strict';
import test from 'node:test';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { randomUUID } from 'node:crypto';
import { createPublication } from '../lib/help/publication-store.ts';
import { publicationConfig, type PublicationRecord } from '../lib/help/publication.ts';
import { publicationProgress, publicationProgressKey } from '../lib/help/publication-progress.ts';
import { publicationSnapshot, runPublication, type PublicationTransport } from '../lib/help/publication-runner.ts';

const config = publicationConfig({ workspace: 'recover', store: 'pg', layer: 'points', schema: 'public', table: 'points', geometry: 'point' });
const fresh = (): PublicationRecord => ({ id: randomUUID(), owner: 'alice', serverId: 'native', target: 'target', config, revision: 0, createdAt: new Date().toISOString(), steps: {} });
test('publication progress isolates owner/connection, rejects credentials and strips foreign fields', () => {
  const value = { owner: 'alice', serverId: 'native', config: { ...config, password: 'never-persist' }, createKey: randomUUID(), recordId: null, targetRevision: 'a'.repeat(64), secret: 'never-persist' };
  assert(!JSON.stringify(publicationProgress(value, 'alice', 'native')).includes('never-persist'));
  assert.equal(publicationProgress(value, 'bob', 'native'), null);
  assert.equal(publicationProgress(value, 'alice', 'foreign'), null);
  assert.equal(publicationProgress({ ...value, config: { ...config, table: 'postgres://secret@host/db' } }, 'alice', 'native'), null);
  assert.equal(publicationProgress({ ...value, recordId: '../foreign' }, 'alice', 'native'), null);
  assert.notEqual(publicationProgressKey('alice', 'native'), publicationProgressKey('bob', 'native'));
  assert.notEqual(publicationProgressKey('alice', 'native'), publicationProgressKey('alice', 'foreign'));
});
test('record creation replay returns the original progress and never overwrites another intent', async () => {
  const dir = await mkdtemp(join(tmpdir(), 'geo-wizard-'));
  try {
    const record = fresh(); record.steps.workspace = { state: 'done', snapshot: 'preserved' };
    assert.equal((await createPublication(dir, record)).created, true);
    const original = await readFile(join(dir, record.id + '.json'), 'utf8');
    const replay = await createPublication(dir, { ...record, steps: {}, createdAt: 'different' });
    assert.equal(replay.created, false); assert.deepEqual(replay.record.steps, record.steps);
    for (const delta of [{ target: 'foreign' }, { config: { ...config, table: 'other' } }]) await assert.rejects(createPublication(dir, { ...record, ...delta }), { status: 409 });
    await assert.rejects(createPublication(dir, { ...record, owner: 'bob' }), { status: 404 });
    assert.equal(await readFile(join(dir, record.id + '.json'), 'utf8'), original);
    await writeFile(join(dir, record.id + '.json'), '{malformed');
    await assert.rejects(createPublication(dir, record), { status: 409 });
    assert.equal(await readFile(join(dir, record.id + '.json'), 'utf8'), '{malformed');
  } finally { await rm(dir, { recursive: true }); }
});
test('pending receipt lookup recovers committed result without a second write', async () => {
  const record = fresh(), key = randomUUID(), body = JSON.stringify({ workspace: { name: config.workspace } });
  record.steps.workspace = { state: 'pending', operationKey: key };
  let writes = 0, reads = 0;
  const transport: PublicationTransport = async (_path, init) => {
    if (init?.lookup) { reads++; assert.equal(init.operationKey, key); return { status: 201, text: '', resultFingerprint: publicationSnapshot(JSON.stringify({ name: config.workspace })) }; }
    if (init?.method) writes++;
    return { status: 200, text: body };
  };
  await runPublication(record, transport, async () => {});
  assert.equal(record.steps.workspace?.state, 'done'); assert.equal(reads, 1); assert.equal(writes, 0);
});
test('unavailable receipt lookup never falls through to mutation; only404 permits same-key retry', async () => {
  for (const status of [404, 503]) {
    const record = fresh(), key = randomUUID(); record.steps.workspace = { state: 'pending', operationKey: key };
    let writes = 0;
    const transport: PublicationTransport = async (_path, init) => {
      if (init?.lookup) return { status, text: '' };
      if (init?.method) { writes++; assert.equal(init.operationKey, key); return { status: 201, text: '' }; }
      return { status: 200, text: JSON.stringify({ workspace: { name: config.workspace } }) };
    };
    if (status === 404) await runPublication(record, transport, async () => {});
    else await assert.rejects(runPublication(record, transport, async () => {}), { status: 503 });
    assert.equal(writes, status === 404 ? 1 : 0);
  }
});
