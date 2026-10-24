import assert from 'node:assert/strict';
import { afterEach, mock, test } from 'node:test';
import { createLatestRequest } from '../lib/map/latest-request';
import { wmsImageLoader } from '../lib/map/wms-image';

afterEach(() => mock.restoreAll());
const tick = () => new Promise<void>((resolve) => setImmediate(resolve));
function deferred<T>() { let resolve!: (value: T) => void; const promise = new Promise<T>((done) => { resolve = done; }); return { promise, resolve }; }
function image() {
  const element = Object.assign(new EventTarget(), { src: '' });
  return { element, wrapper: { getImage: () => element } as unknown as Parameters<ReturnType<typeof wmsImageLoader>>[0] };
}
function urls() {
  const created: Blob[] = [], revoked: string[] = [];
  mock.method(URL, 'createObjectURL', (blob: Blob) => { created.push(blob); return `blob:owned-${created.length}`; });
  mock.method(URL, 'revokeObjectURL', (url: string) => { revoked.push(url); }); return { created, revoked };
}
const png = () => new Response(new Blob(['image'], { type: 'image/png' }), { headers: { 'content-type': 'image/png' } });

test('a newer click cancels the old transport and rejects its late decode', async () => {
  const requests = createLatestRequest(), decoded = deferred<number>();
  const old = requests.begin(), result = decoded.promise.then((value) => old.isCurrent() ? value : null);
  const latest = requests.begin(); decoded.resolve(7);
  assert.equal(old.signal.aborted, true); assert.equal(await result, null); assert.equal(latest.isCurrent(), true);
  requests.cancel(); assert.equal(latest.isCurrent(), false);
});

test('independent mounted maps do not cancel each other', () => {
  const a = createLatestRequest(), b = createLatestRequest(), first = a.begin(), second = b.begin();
  a.cancel(); assert.equal(first.isCurrent(), false); assert.equal(second.isCurrent(), true); b.cancel();
});

test('a delayed old image cannot replace the latest image or loading identity', async () => {
  const calls = [deferred<Response>(), deferred<Response>()], asked: RequestInit[] = [], errors: string[] = [], u = urls();
  mock.method(globalThis, 'fetch', (_src: unknown, init: RequestInit) => { asked.push(init); return calls[asked.length - 1].promise; });
  const load = wmsImageLoader((e) => errors.push(e), { headers: { 'x-tastegeo-connection': 'a' } }), old = image(), latest = image();
  load(old.wrapper, '/old'); load(latest.wrapper, '/latest'); calls[1].resolve(png()); await tick(); calls[0].resolve(png()); await tick();
  assert.equal(asked[0].signal?.aborted, true); assert.equal(asked[1].cache, 'no-store'); assert.deepEqual(asked[1].headers, { 'x-tastegeo-connection': 'a' });
  assert.equal(old.element.src, ''); assert.equal(latest.element.src, 'blob:owned-1'); assert.equal(load.isCurrent(old.wrapper), false); assert.equal(load.isCurrent(latest.wrapper), true); assert.deepEqual(errors, []);
  latest.element.dispatchEvent(new Event('load')); assert.equal(u.revoked.length, 1); load.cancel(); assert.equal(u.revoked.length, 1);
});

test('cancellation during blob decoding does not allocate a URL or publish an image', async () => {
  const blob = deferred<Blob>(), response = png(), target = image(), u = urls();
  mock.method(response, 'blob', () => blob.promise); mock.method(globalThis, 'fetch', async () => response);
  const load = wmsImageLoader(() => assert.fail('cancelled image must be silent'));
  load(target.wrapper, '/image'); await tick(); load.cancel(); blob.resolve(new Blob(['old'])); await tick();
  assert.equal(target.element.src, ''); assert.equal(u.created.length, 0); assert.equal(load.isCurrent(target.wrapper), false);
});

test('a connection change suppresses old image successes and errors', async () => {
  let current = true, count = 0; const calls = [deferred<Response>(), deferred<Response>()], errors: string[] = [], u = urls();
  mock.method(globalThis, 'fetch', () => calls[count++].promise);
  const load = wmsImageLoader((e) => errors.push(e), { isCurrent: () => current }), a = image(), b = image();
  load(a.wrapper, '/a'); current = false; calls[0].resolve(png()); await tick(); assert.equal(a.element.src, ''); assert.equal(u.created.length, 0);
  load(b.wrapper, '/b'); calls[1].resolve(new Response('<ServiceException>old server</ServiceException>', { status: 500 })); await tick();
  assert.equal(b.element.src, ''); assert.deepEqual(errors, []); load.cancel();
});

test('a stale error after a fresh image never blanks the fresh map', async () => {
  const calls = [deferred<Response>(), deferred<Response>()], errors: string[] = []; urls(); let count = 0;
  mock.method(globalThis, 'fetch', () => calls[count++].promise);
  const load = wmsImageLoader((e) => errors.push(e)), old = image(), latest = image();
  load(old.wrapper, '/old'); load(latest.wrapper, '/new'); calls[1].resolve(png()); await tick(); calls[0].resolve(new Response('old failure', { status: 503 })); await tick();
  assert.equal(latest.element.src, 'blob:owned-1'); assert.equal(old.element.src, ''); assert.deepEqual(errors, []); load.cancel();
});
