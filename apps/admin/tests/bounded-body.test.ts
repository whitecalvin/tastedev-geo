import assert from 'node:assert/strict';
import { test } from 'node:test';
import { NextRequest } from 'next/server';
import { BodyReadError, readBodyBytes, readBodyText } from '../lib/http/bounded-body';
import { redactBody } from '../lib/auth/audit';

function source(parts: Uint8Array<ArrayBuffer>[], length?: string) {
  let pulls = 0, cancelled = 0;
  const body = new ReadableStream<Uint8Array<ArrayBuffer>>({
    pull(controller) { pulls++; const part = parts.shift(); if (part) controller.enqueue(part); else controller.close(); },
    cancel() { cancelled++; },
  }, { highWaterMark: 0 });
  return { body, headers: new Headers(length === undefined ? {} : { 'content-length': length }), counts: () => ({ pulls, cancelled }) };
}
const bytes = (text: string) => new TextEncoder().encode(text);
const failure = (status: number, code: string) => (e: unknown) => e instanceof BodyReadError && e.status === status && e.code === code;

test('declared oversized bodies are cancelled without pulling or trusting unsafe numeric headers', async () => {
  for (const length of ['5', '9007199254740999999999']) {
    const input = source([bytes('secret')], length);
    await assert.rejects(readBodyBytes(input, 4), failure(413, 'PAYLOAD_TOO_LARGE'));
    assert.deepEqual(input.counts(), { pulls: 0, cancelled: 1 });
  }
});

test('streaming byte limit accepts the exact UTF8 boundary and rejects one extra byte regardless of declared size', async () => {
  const text = '한글'; const data = bytes(text);
  assert.equal(await readBodyText(source([data.slice(0, 1), data.slice(1, 4), data.slice(4)]), 6), text);
  for (const length of [undefined, '1', '6']) {
    const input = source([data, bytes('!')], length);
    await assert.rejects(readBodyBytes(input, 6), failure(413, 'PAYLOAD_TOO_LARGE'));
    assert.equal(input.counts().cancelled, 1);
  }
});

test('malformed length never disables streaming bounds', async () => {
  for (const length of ['-1', '+1', '1e3', '3.5', 'abc', '1, 2']) {
    const input = source([], length);
    await assert.rejects(readBodyBytes(input, 4), failure(400, 'INVALID_CONTENT_LENGTH'));
    assert.equal(input.counts().pulls, 0);
  }
});

test('empty and highly fragmented frames preserve bytes without a per-frame body accumulator', async () => {
  const pieces = Array.from({ length: 20_000 }, (_, index) => index % 2 ? bytes('x') : new Uint8Array(0));
  assert.equal(await readBodyText(source(pieces), 10_000), 'x'.repeat(10_000));
  let cancelled = false;
  const empty = new ReadableStream<Uint8Array<ArrayBuffer>>({ pull(c) { c.enqueue(new Uint8Array(0)); }, cancel() { cancelled = true; } });
  await assert.rejects(readBodyBytes({ body: empty, headers: new Headers() }, 16, { timeoutMs: 20 }), failure(408, 'REQUEST_TIMEOUT'));
  assert.equal(cancelled, true);
});

test('stalled reads time out without waiting for a malicious cancellation promise', async () => {
  let cancelled = false;
  const body = new ReadableStream<Uint8Array<ArrayBuffer>>({ cancel() { cancelled = true; return new Promise(() => {}); } });
  await assert.rejects(readBodyBytes({ body, headers: new Headers() }, 16, { timeoutMs: 20 }), failure(408, 'REQUEST_TIMEOUT'));
  assert.equal(cancelled, true);
});

test('abort cancels a pending read and an already aborted request is never pulled', async () => {
  const controller = new AbortController();
  const pending = readBodyBytes({ body: new ReadableStream(), headers: new Headers() }, 16, { signal: controller.signal });
  controller.abort(); await assert.rejects(pending, failure(408, 'REQUEST_ABORTED'));
  const input = source([bytes('secret')]);
  await assert.rejects(readBodyBytes(input, 16, { signal: controller.signal }), failure(408, 'REQUEST_ABORTED'));
  assert.equal(input.counts().pulls, 0);
  const early = new AbortController();
  const broken = new ReadableStream<Uint8Array<ArrayBuffer>>({ start(c) { early.signal.addEventListener('abort', () => c.error(Error('transport abort first'))); } });
  const interrupted = readBodyBytes({ body: broken, headers: new Headers() }, 16, { signal: early.signal });
  early.abort(); await assert.rejects(interrupted, failure(408, 'REQUEST_ABORTED'));
});

test('broken transport fails closed while bounded diagnostic prefixes cancel excess data', async () => {
  await assert.rejects(readBodyBytes({ body: new ReadableStream({ start(c) { c.error(Error('fixture')); } }), headers: new Headers() }, 16), failure(400, 'INVALID_BODY'));
  const input = source([bytes('12345678'), bytes('must not be read')], '9999');
  assert.equal(await readBodyText(input, 4, { truncate: true }), '1234');
  assert.deepEqual(input.counts(), { pulls: 1, cancelled: 1 });
});

test('one bounded read can replay a NextRequest with its URL cookies headers and bytes intact', async () => {
  const original = new NextRequest('http://localhost/api/test?mode=check', { method: 'POST', body: '한글', headers: { cookie: 'fixture=value', 'x-target': 'fixed' } });
  const data = await readBodyBytes(original, 6);
  const replay = new NextRequest(original, { body: data });
  assert.equal(replay.nextUrl.searchParams.get('mode'), 'check');
  assert.equal(replay.cookies.get('fixture')?.value, 'value');
  assert.equal(replay.headers.get('x-target'), 'fixed');
  assert.equal(await replay.text(), '한글');
});

test('audit refuses oversized and partial JSON rather than exposing unredacted secret prefixes', () => {
  assert.equal(redactBody(JSON.stringify({ password: 'fixture', value: '한'.repeat(8192) })), '[body omitted: audit byte limit]');
  assert.equal(redactBody(redactBody('x'.repeat(8193))), '[body omitted: audit byte limit]');
  const expanded = JSON.stringify(Array.from({ length: 1000 }, () => '한'));
  assert.ok(Buffer.byteLength(expanded) <= 8192);
  assert.ok(Buffer.byteLength(redactBody(expanded)) <= 8192);
  assert.equal(redactBody('{"password":"fixture",'), '[body omitted: invalid JSON]');
  assert.doesNotMatch(redactBody('{"password":"fixture","name":"allowed"}'), /fixture/);
});
