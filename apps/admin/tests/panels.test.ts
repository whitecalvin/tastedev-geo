import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { installRequestLog, redactBody, redactUrl, requestLog } from '@/components/request-log';
import { flattenProperties, resourceOfHref } from '@/components/property-panel';

describe('request log', () => {
  it('does not count requests the screen cancelled as errors, but counts timeouts and network failures', async () => {
    const saved = globalThis.window;
    const reply = (_input: RequestInfo | URL, init?: RequestInit) => init?.signal?.aborted ? Promise.reject(init.signal.reason) : Promise.reject(new TypeError('network'));
    globalThis.window = { fetch: reply, location: { href: 'http://localhost/admin', origin: 'http://localhost' }, dispatchEvent: () => true } as unknown as typeof globalThis.window;
    try {
      installRequestLog();
      await assert.rejects(window.fetch('/api/tastegeo/map?a=1', { signal: AbortSignal.abort() }));
      await assert.rejects(window.fetch('/api/tastegeo/map?a=2', { signal: AbortSignal.abort(new DOMException('late', 'TimeoutError')) }));
      await assert.rejects(window.fetch('/api/tastegeo/map?a=3'));
      assert.deepEqual(requestLog().map((one) => one.failed), [false, true, true]);
    } finally { globalThis.window = saved; }
  });

  it('hides secrets in logged request bodies', () => {
    const body = JSON.stringify({ name: 'GIS', authMode: 'basic', username: 'admin', secret: 'p"ass', nested: { passwd: 'x', token: 'tkn', currentPassword: 'old' } });
    const hidden = redactBody(body);
    assert.doesNotMatch(hidden, /p\\"ass|"x"|tkn|old/);
    assert.match(hidden, /"secret":"••••"/);
    assert.match(hidden, /"username":"admin"/);
  });

  it('hides authentication keys in logged addresses and bodies', () => {
    const url = redactUrl(new URL('http://admin.invalid/api/tastegeo/map?layers=a%3Ab&AuthKey=abc123&apiKey=z'));
    assert.equal(url, '/api/tastegeo/map?layers=a%3Ab&AuthKey=••••&apiKey=••••');
    assert.equal(redactUrl(new URL('http://admin.invalid/api/tastegeo/wps')), '/api/tastegeo/wps');
    assert.match(redactBody('{"authkey":"abc123"}'), /"authkey":"••••"/);
  });
});

describe('property panel', () => {
  it('reads the catalog resource behind a tree node address', () => {
    assert.deepEqual(resourceOfHref('/admin/catalog/layers/view?workspace=sf&name=roads'), { resource: 'layers', workspace: 'sf', name: 'roads' });
    assert.deepEqual(resourceOfHref('/admin/catalog/styles/edit?name=point'), { resource: 'global-styles', workspace: undefined, name: 'point' });
    assert.deepEqual(resourceOfHref('/admin/catalog/styles/edit?workspace=sf&name=line'), { resource: 'styles', workspace: 'sf', name: 'line' });
    assert.deepEqual(resourceOfHref('/admin/catalog/feature-types?workspace=sf&store=pg&name=roads'), { resource: 'feature-types', workspace: 'sf', store: 'pg', name: 'roads' });
    assert.equal(resourceOfHref('/admin/catalog/datastores?workspace=sf'), null);
    assert.equal(resourceOfHref('/admin/dashboard'), null);
    assert.equal(resourceOfHref(undefined), null);
  });

  it('flattens a REST document into rows', () => {
    const rows = flattenProperties({ layer: { name: 'roads', queryable: true, styles: { style: [{ name: 'a' }, { name: 'b' }] }, keywords: ['x', 'y'], empty: {}, none: null, many: Array.from({ length: 30 }, (_, index) => ({ index })) } });
    assert.deepEqual(rows, [
      ['layer.name', 'roads'], ['layer.queryable', 'true'], ['layer.styles.style[0].name', 'a'], ['layer.styles.style[1].name', 'b'],
      ['layer.keywords', 'x, y'], ['layer.empty', '{}'], ['layer.none', ''], ['layer.many', '[30개]'],
    ]);
    assert.equal(flattenProperties({ a: Array.from({ length: 10 }, (_, index) => ({ index })) }, 3).length, 3);
  });
});
