import assert from 'node:assert/strict';
import { it } from 'node:test';
import { randomUUID } from 'node:crypto';
import { mkdtemp, rm, writeFile, readFile } from 'node:fs/promises';
import { tmpdir, hostname } from 'node:os';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { join } from 'node:path';
import { publicationConfig, publicationRequest, type PublicationRecord } from '@/lib/help/publication';
import { publicationDirectory, readPublication, savePublication, withPublicationLock } from '@/lib/help/publication-store';
import { publicationSnapshot, runPublication, type PublicationTransport } from '@/lib/help/publication-runner';
import { publicPublication } from '@/lib/help/publication';

const config = publicationConfig({ workspace: 'new_work', store: 'pg', layer: 'roads', schema: 'public', table: 'roads', geometry: 'point' });
const fresh = (): PublicationRecord => ({ id: randomUUID(), owner: 'account-a', serverId: 'server-a', target: 'target', config, revision: 0, createdAt: new Date().toISOString(), steps: {} });
it('rejects credentials/path injection and produces PostGIS reference/SLD requests', () => {
  for (const value of ['../foreign', 'a/b', 'a?recurse=true', 'a<script>', 'a'.repeat(64)]) assert.throws(() => publicationConfig({ ...config, workspace: value }));
  assert.throws(() => publicationConfig({ ...config, geometry: 'unknown' }));
  const request = publicationRequest(config, 'datastore');
  assert.equal(JSON.parse(request.body!).dataStore.connectionParameters.secretReference.string, 'POSTGIS_URL');
  assert(!request.body!.includes('password'));
  assert(publicationRequest(config, 'style').body!.includes('<PointSymbolizer>'));
  assert(publicationRequest(config, 'apply').detail.endsWith('/layers/roads.json'));
});
it('persists account/connection isolation and refuses overlapping cross-worker leases', async () => {
  const dir = await mkdtemp(join(tmpdir(), 'geo-publication-'));
  try {
    const record = fresh(); await savePublication(dir, record);
    assert.deepEqual(await readPublication(dir, record.id, record.owner, record.serverId), record);
    for (const [owner, server] of [['account-b', 'server-a'], ['account-a', 'server-b']]) await assert.rejects(readPublication(dir, record.id, owner, server), { status: 404 });
    await withPublicationLock(dir, record.id, async () => { await assert.rejects(withPublicationLock(dir, record.id, async () => {}), { status: 409 }); });
    await withPublicationLock(dir, record.id, async () => {});
    assert.throws(() => publicationDirectory({ TASTEGEO_ADMIN_PUBLICATIONS_DIR: 'relative' }), { status: 503 });
  } finally { await rm(dir, { recursive: true }); }
});
it('durably records intent before dispatch and resumes failed step without repeating completed writes', async () => {
  const record = fresh(), data = new Map<string, string>(), writes: string[] = [], snapshots: string[] = [];
  let failStore = true;
  const transport: PublicationTransport = async (path, init) => {
    if (!init?.method) return { status: data.has(path) ? 200 : 404, text: data.get(path) ?? '', etag: '"' + 'a'.repeat(64) + '"' };
    assert(snapshots.at(-1)?.includes('pending'));
    writes.push(path);
    if (path.endsWith('/datastores.json') && failStore) return { status: 400, text: 'unavailable reference' };
    const step = path === '/rest/workspaces.json' ? 'workspace' : 'datastore';
    data.set(publicationRequest(config, step).detail, JSON.stringify({ name: step }));
    return { status: 201, text: '' };
  };
  const save = async () => { snapshots.push(JSON.stringify(record)); };
  await runPublication(record, transport, save);
  await assert.rejects(runPublication(record, transport, save), { status: 400 });
  assert.equal(record.steps.workspace?.state, 'done'); assert.equal(record.steps.datastore?.state, 'failed');
  failStore = false; await runPublication(record, transport, save);
  assert.equal(writes.filter(path => path === '/rest/workspaces.json').length, 1);
  assert.equal(record.steps.datastore?.state, 'done');
});
it('never adopts existing or ambiguous resources and detects edits to completed resources', async () => {
  const record = fresh(); let writes = 0;
  const transport: PublicationTransport = async (_path, init) => { if (init?.method) writes++; return { status: 200, text: '{"workspace":{"name":"other"}}' }; };
  await assert.rejects(runPublication(record, transport, async () => {}), { status: 409 });
  record.steps.workspace = { state: 'done', snapshot: publicationSnapshot('{"name":"original"}') };
  await assert.rejects(runPublication(record, transport, async () => {}), { status: 409 });
  assert.equal(writes, 0);
});
it('refuses unprotected layer updates and sends the read ETag on protected updates', async () => {
  const record = fresh(); for (const step of ['workspace', 'datastore', 'featuretype', 'style'] as const) record.steps[step] = { state: 'done' };
  record.layerSnapshot = publicationSnapshot('{"layer":{"queryable":false}}');
  await assert.rejects(runPublication(record, async () => ({ status: 200, text: '{"layer":{"queryable":false}}' }), async () => {}), { status: 409 });
  let written = false;
  const transport: PublicationTransport = async (_path, init) => {
    if (init?.method) { assert.equal(init.etag, '"' + 'a'.repeat(64) + '"'); written = true; return { status: 412, text: '' }; }
    return { status: 200, text: '{"layer":{"queryable":false}}', etag: '"' + 'a'.repeat(64) + '"' };
  };
  await assert.rejects(runPublication(record, transport, async () => {}), { status: 409 }); assert(written); assert.equal(record.steps.apply?.status, 412);
});
it('recovers successful create readback without a second POST', async () => {
  const record = fresh(); record.steps.workspace = { state: 'applied', status: 201 }; let writes = 0;
  await runPublication(record, async (_path, init) => { if (init?.method) writes++; return { status: 200, text: '{"workspace":{"name":"new_work"}}' }; }, async () => {});
  assert.equal(record.steps.workspace?.state, 'done'); assert.equal(writes, 0); assert.equal(record.revision, 1);
});
it('does not report a failed map verification as applied or repeat prior catalog writes', async () => {
  const record = fresh(); for (const step of ['workspace', 'datastore', 'featuretype', 'style', 'apply'] as const) record.steps[step] = { state: 'done' };
  let brokenMap = true, writes = 0;
  const transport: PublicationTransport = async (path, init) => {
    if (init?.method && init.method !== 'GET') writes++;
    return path.startsWith('/wfs') ? { status: 200, text: '{"features":[{"id":1}]}' } : { status: brokenMap ? 503 : 200, text: '', image: brokenMap ? undefined : 'png' };
  };
  await assert.rejects(runPublication(record, transport, async () => {}), { status: 503 });
  assert.equal(record.steps.verify?.state, 'failed'); assert.equal(record.steps.verify?.status, 503);
  brokenMap = false; const result = await runPublication(record, transport, async () => {});
  assert.equal(record.steps.verify?.state, 'done'); assert.equal(result.features, 1); assert.equal(writes, 0);
});
it('detects hidden datastore changes even when the redacted JSON body is identical', async () => {
  const record = fresh(); record.steps.workspace = { state: 'done' };
  const text = '{"dataStore":{"connectionParameters":{"redacted":true}}}';
  record.steps.datastore = { state: 'done', snapshot: publicationSnapshot(text), etag: '"' + 'a'.repeat(64) + '"' };
  let writes = 0;
  await assert.rejects(runPublication(record, async (_path, init) => { if (init?.method) writes++; return { status: 200, text, etag: '"' + 'b'.repeat(64) + '"' }; }, async () => {}), { status: 409 });
  delete record.steps.datastore.etag;
  await assert.rejects(runPublication(record, async () => ({ status: 200, text }), async () => {}), { status: 409 });
  assert.equal(writes, 0);
});
it('reuses the durable operation key after a committed response disappears; no duplicate create', async () => {
  const record = fresh(), receipts = new Map<string, string>(); let writes = 0, lose = true;
  const keys: string[] = [];
  const transport: PublicationTransport = async (_path, init) => {
    if (!init?.method) return { status: writes ? 200 : 404, text: '{"workspace":{"name":"new_work"}}' };
    assert(init.operationKey); keys.push(init.operationKey);
    const payload = JSON.stringify(init.operation);
    if (receipts.has(init.operationKey)) assert.equal(receipts.get(init.operationKey), payload);
    else { receipts.set(init.operationKey, payload); writes++; }
    if (lose) { lose = false; throw Error('response lost after commit'); }
    return { status: 201, text: '' };
  };
  let persisted = '';
  await assert.rejects(runPublication(record, transport, async () => { persisted = JSON.stringify(record); }), { status: 503 });
  const restored = JSON.parse(persisted) as PublicationRecord;
  await runPublication(restored, transport, async () => {});
  assert.equal(restored.steps.workspace?.state, 'done'); assert.equal(writes, 1); assert.equal(keys[0], keys[1]);
  assert(!JSON.stringify(publicPublication(restored)).includes(keys[0]));
});
it('never sends a mutation when intent cannot be saved', async () => {
  let writes = 0;
  await assert.rejects(runPublication(fresh(), async (_path, init) => { if (init?.method) writes++; return { status: 404, text: '' }; }, async () => { throw Error('disk unavailable'); }));
  assert.equal(writes, 0);
});
it('refuses changed readback after a committed operation instead of adopting it', async () => {
  const record = fresh(); let created = false;
  await assert.rejects(runPublication(record, async (_path, init) => {
    if (init?.method) { created = true; return { status: 201, text: '', resultFingerprint: publicationSnapshot('{"name":"new_work"}') }; }
    return { status: created ? 200 : 404, text: '{"workspace":{"name":"foreign"}}' };
  }, async () => {}), { status: 409 });
  assert.equal(record.steps.workspace?.state, 'applied'); assert(record.steps.workspace?.operationKey);
});
it('recovers only dead same-host leases and refuses live, foreign and unverifiable leases', async () => {
  const directory = await mkdtemp(join(tmpdir(), 'geo-lease-')), id = randomUUID(), path = join(directory, id + '.lock');
  const child = spawn(process.execPath, ['-e', 'setInterval(()=>{},1000)'], { windowsHide: true, stdio: 'ignore' });
  try {
    await once(child, 'spawn'); const pid = child.pid!;
    const lease = { pid, host: hostname(), nonce: randomUUID(), at: '2000-01-01T00:00:00Z' };
    await writeFile(path, JSON.stringify(lease));
    await assert.rejects(withPublicationLock(directory, id, async () => {}), { status: 409 });
    child.kill(); await once(child, 'exit');
    await withPublicationLock(directory, id, async recovered => { assert(recovered); });
    assert.equal(await readFile(path).catch(() => null), null);
    for (const entry of [{ ...lease, host: 'foreign-host' }, { pid }, { ...lease, pid: process.pid }]) {
      await writeFile(path, JSON.stringify(entry));
      await assert.rejects(withPublicationLock(directory, id, async () => {}), { status: 409 });
      assert.deepEqual(JSON.parse(await readFile(path, 'utf8')), entry);
    }
  } finally { if (child.exitCode === null) child.kill(); await rm(directory, { recursive: true }); }
});
