import assert from 'node:assert/strict';
import { mkdtemp, readdir, rmdir } from 'node:fs/promises';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { test } from 'node:test';
import { revalidateResponse, ResponseReadError } from '../lib/servers/server-response-version';
import { MAX_DOWNLOADS } from '../lib/servers/response-spool';
import { ConnectionConflict } from '../lib/servers/connections';

const fail = (code: string) => (e: unknown) => e instanceof ResponseReadError && e.code === code;
const allow = async () => null;
const bytes = (s: string) => new TextEncoder().encode(s);
async function rootTest(run: (root: string) => Promise<void>) {
  const root = await mkdtemp(join(tmpdir(), 'tastegeo-output-'));
  try { await run(root); assert.deepEqual(await readdir(root), []); }
  finally { await rmdir(root); }
}

test('oversized declarations fail before pulling; MIME and attachment cannot widen document policy', async () => {
  let pulls = 0, cancelled = 0;
  const body = new ReadableStream<Uint8Array>({ pull(c) { pulls++; c.enqueue(bytes('x')); }, cancel() { cancelled++; } }, { highWaterMark: 0 });
  await assert.rejects(revalidateResponse(new Response(body, { headers: { 'content-length': '17', 'content-type': 'application/zip', 'content-disposition': 'attachment' } }), allow, { maxBytes: 16 }), fail('UPSTREAM_RESPONSE_TOO_LARGE'));
  assert.equal(pulls, 0); assert.equal(cancelled, 1);
});

test('chunked exact boundary preserves bytes; overflow and mismatched or invalid lengths fail closed', async () => {
  const input = '한글';
  assert.equal(await (await revalidateResponse(new Response(input), allow, { maxBytes: 6 })).text(), input);
  await assert.rejects(revalidateResponse(new Response(input + '!'), allow, { maxBytes: 6 }), fail('UPSTREAM_RESPONSE_TOO_LARGE'));
  for (const length of ['-1', 'abc', '1,2', '3']) await assert.rejects(revalidateResponse(new Response('kept', { headers: { 'content-length': length } }), allow), fail('UPSTREAM_RESPONSE_LENGTH'));
});

test('decoded gzip bytes set the limit and compressed headers are not replayed', async () => {
  const init = { headers: { 'content-encoding': 'gzip', 'content-length': '2', etag: '"compressed"' } };
  await assert.rejects(revalidateResponse(new Response('decoded', init), allow, { maxBytes: 6 }), fail('UPSTREAM_RESPONSE_TOO_LARGE'));
  const result = await revalidateResponse(new Response('decoded', init), allow, { maxBytes: 7 });
  assert.equal(await result.text(), 'decoded'); assert.equal(result.headers.get('content-encoding'), null); assert.equal(result.headers.get('content-length'), null);
  await assert.rejects(revalidateResponse(new Response('x', { headers: { 'content-encoding': 'unknown' } }), allow), fail('UPSTREAM_RESPONSE_ENCODING'));
});

test('null and empty bodies retain status, HEAD representation length and EOF validation', async () => {
  let checked = 0;
  const result = await revalidateResponse(new Response(null, { status: 204, headers: { 'content-length': '99999999' } }), async () => { checked++; return null; }, { maxBytes: 1 });
  assert.equal(result.status, 204); assert.equal(result.body, null); assert.equal(checked, 1);
  assert.equal(result.headers.get('content-length'), '99999999');
  assert.equal(await (await revalidateResponse(new Response(''), allow)).text(), '');
});

test('stalled and cancelled response reads terminate without waiting for cancel completion', async () => {
  const stream = new ReadableStream<Uint8Array>({ cancel() { return new Promise(() => {}); } });
  await assert.rejects(revalidateResponse(new Response(stream), allow, { timeoutMs: 20 }), fail('UPSTREAM_TIMEOUT'));
  const stop = new AbortController();
  const pending = revalidateResponse(new Response(new ReadableStream()), allow, { signal: stop.signal });
  stop.abort(); await assert.rejects(pending, fail('UPSTREAM_RESPONSE_ABORTED'));
});

test('disk staging preserves binary bytes, range status and headers without named temporary data', async () => rootTest(async root => {
  const data = new Uint8Array([0, 255, 4, 13, 10]);
  const result = await revalidateResponse(new Response(data, { status: 206, headers: { 'content-range': 'bytes 4-8/9', 'content-length': '5', 'content-type': 'application/octet-stream' } }), allow, { policy: 'download', maxBytes: 5, spoolRoot: root });
  assert.deepEqual(await readdir(root), []);
  assert.equal(result.status, 206); assert.equal(result.headers.get('content-range'), 'bytes 4-8/9');
  assert.deepEqual(new Uint8Array(await result.arrayBuffer()), data);
}));

test('changed target at upstream EOF returns409 and cleans the private file before exposure', async () => rootTest(async root => {
  const result = await revalidateResponse(new Response('old data'), async () => Response.json({ code: 'changed' }, { status: 409 }), { policy: 'download', spoolRoot: root });
  assert.equal(result.status, 409); assert.deepEqual(await result.json(), { code: 'changed' });
  const conflict = new ConnectionConflict(409, 'CONNECTION_CHANGED', 'changed');
  await assert.rejects(revalidateResponse(new Response('old data'), async () => { throw conflict; }, { policy: 'download', spoolRoot: root }), error => error === conflict);
  await new Promise(resolve => setTimeout(resolve, 20));
}));

test('download ceiling and malformed lengths fail before exposure and release their leases', async () => rootTest(async root => {
  await assert.rejects(revalidateResponse(new Response('too many'), allow, { policy: 'download', maxBytes: 3, spoolRoot: root }), fail('UPSTREAM_RESPONSE_TOO_LARGE'));
  await new Promise(r => setTimeout(r, 20));
  await assert.rejects(revalidateResponse(new Response('x', { headers: { 'content-length': '2' } }), allow, { policy: 'download', spoolRoot: root }), fail('UPSTREAM_RESPONSE_LENGTH'));
  await new Promise(r => setTimeout(r, 20));
}));

test('download quota bounds unconsumed files; cancellation releases capacity', async () => rootTest(async root => {
  const held: Response[] = [];
  try {
    for (let i = 0; i < MAX_DOWNLOADS; i++) held.push(await revalidateResponse(new Response('private'), allow, { policy: 'download', spoolRoot: root }));
    await assert.rejects(revalidateResponse(new Response('excess'), allow, { policy: 'download', spoolRoot: root }), fail('UPSTREAM_RESPONSE_BUSY'));
    await held.shift()!.body!.cancel();
    held.push(await revalidateResponse(new Response('replacement'), allow, { policy: 'download', spoolRoot: root }));
  } finally { for (const response of held) await response.body!.cancel(); }
}));

test('idle unconsumed downloads expire and do not retain quota or data', async () => rootTest(async root => {
  const result = await revalidateResponse(new Response('private'), allow, { policy: 'download', spoolRoot: root, idleMs: 20 });
  await new Promise(r => setTimeout(r, 50));
  await assert.rejects(result.text(), fail('UPSTREAM_RESPONSE_IDLE'));
}));

test('connection change after staging interrupts output rather than finishing an old download', async () => rootTest(async root => {
  let changed = false;
  const result = await revalidateResponse(new Response('private'), async () => changed ? Response.json({}, { status: 409 }) : null, { policy: 'download', spoolRoot: root });
  changed = true;
  await assert.rejects(result.text(), fail('CONNECTION_CHANGED'));
  await result.body?.cancel().catch(() => undefined);
}));

test('upstream deadline ends at staging EOF; consumer cancellation still closes delivery', async () => rootTest(async root => {
  const upstream = new AbortController(), consumer = new AbortController();
  const result = await revalidateResponse(new Response('slow consumer'), allow, { policy: 'download', spoolRoot: root, signal: upstream.signal, consumerSignal: null });
  upstream.abort(); assert.equal(await result.text(), 'slow consumer');
  const cancelled = await revalidateResponse(new Response('private'), allow, { policy: 'download', spoolRoot: root, consumerSignal: consumer.signal });
  consumer.abort(); await assert.rejects(cancelled.text(), fail('UPSTREAM_RESPONSE_ABORTED'));
}));
